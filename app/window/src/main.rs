//! The window. It shows the pages of `studio/`, which ask for work through the commands here.

// A console window would only be in the way.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod builds;
mod choices;
mod games;
mod library;
mod models;
mod open;
mod others;
mod picture;
mod update;
mod watch;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use onesona_installer::game::Pack;
use onesona_installer::{Computer, Installer};
use sona::Package;
use sona_convert::Offer;
use tauri::Manager;
use tauri::ipc::Channel;

use choices::Choices;
use update::Program;

/// Our mods and the sample avatar, packed by `build.rs`.
const PACK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/mods.zip"));

#[cfg(windows)]
const NO_WEBVIEW: &str = "Onesona needs WebView2 from Microsoft, which is not on this computer. Get it here:\n\
    Нужна программа WebView2 от Microsoft, а на этом компьютере её нет. Скачайте её здесь:\n\n\
    https://developer.microsoft.com/microsoft-edge/webview2";
#[cfg(not(windows))]
const NO_WEBVIEW: &str = "Onesona needs WebKitGTK 4.1, which is not on this computer.";

pub struct App {
    /// Sona's folder with avatars and settings.
    sona: PathBuf,
    installer: Mutex<Installer>,
    choices: Mutex<Choices>,
    /// Stops a download for an installation.
    cancelled: AtomicBool,
    /// Stops a download for a build.
    stopped: AtomicBool,
    /// Taking pictures of heroes out of Deadlock takes a while and is done once.
    portraits: Mutex<()>,
    /// Held while avatars that were built go into a game or out of it.
    builds: Mutex<()>,
    program: Program,
    /// The avatar that was opened last, until somebody takes it.
    opened: Mutex<Option<Package>>,
    /// Pictures of avatars, by their file and its state.
    icons: Mutex<HashMap<String, Vec<u8>>>,
    /// Files out of which the player still chooses a model.
    offer: Mutex<Option<Arc<Offer>>>,
    /// Hears about files over the window.
    drops: Mutex<Option<Channel<models::Drag>>>,
}

impl App {
    fn start() -> Result<Self, Box<dyn std::error::Error>> {
        let sona = sona_native::default_home().ok_or("this computer has no folder for application data")?;
        let mut choices = Choices::load(&sona);
        let installer =
            Installer::new(Pack::read(PACK.to_vec(), cfg!(target_os = "linux"))?, look(&sona), choices.folders.clone());
        installer.recover();
        let known = choices.samples.clone();
        installer.welcome(&mut choices.samples)?;
        if choices.samples != known {
            choices.save(&sona)?;
        }
        Ok(Self {
            sona,
            installer: installer.into(),
            choices: choices.into(),
            cancelled: AtomicBool::new(false),
            stopped: AtomicBool::new(false),
            portraits: Mutex::default(),
            builds: Mutex::default(),
            program: Program::start()?,
            opened: Mutex::default(),
            icons: Mutex::default(),
            offer: Mutex::default(),
            drops: Mutex::default(),
        })
    }

    fn kept_installer(&self) -> MutexGuard<'_, Installer> {
        self.installer.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The installer with what is known about this computer. It is a copy, so that nobody waits for a long installation.
    fn installer(&self) -> Installer {
        self.kept_installer().clone()
    }

    /// The same after another look at this computer.
    fn fresh_installer(&self) -> Installer {
        let computer = look(&self.sona);
        let mut installer = self.kept_installer();
        installer.computer = computer;
        installer.clone()
    }

    /// Whether a game is running at this moment.
    fn is_running(&self, id: &str) -> bool {
        let installer = self.fresh_installer();
        installer.pack.game(id).is_ok_and(|game| installer.computer.runs(game))
    }

    fn choices(&self) -> MutexGuard<'_, Choices> {
        self.choices.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn opened(&self) -> MutexGuard<'_, Option<Package>> {
        self.opened.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn icons(&self) -> MutexGuard<'_, HashMap<String, Vec<u8>>> {
        self.icons.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn offer(&self) -> MutexGuard<'_, Option<Arc<Offer>>> {
        self.offer.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn drops(&self) -> MutexGuard<'_, Option<Channel<models::Drag>>> {
        self.drops.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Looks for games and running programs. `sona` is Sona's folder.
fn look(sona: &std::path::Path) -> Computer {
    let home = std::env::home_dir().unwrap_or_default();
    // What is in there on Windows lies in the home folder elsewhere, such as `.minecraft`.
    let appdata = std::env::var_os("APPDATA").map_or_else(|| home.clone(), PathBuf::from);
    Computer::look(home, appdata, sona.to_owned())
}

/// Without a window there is no other place to say why the program does not start.
#[cfg(windows)]
fn complain(text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW};
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (text, title) = (wide(text), wide("Onesona"));
    // SAFETY: both texts end with a zero and live until the player closes the box.
    unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_ICONERROR) };
}

#[cfg(not(windows))]
fn complain(text: &str) {
    eprintln!("{text}");
}

fn main() {
    if tauri::webview_version().is_err() {
        return complain(NO_WEBVIEW);
    }
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        usual(panic);
        // Other threads only work for the window, which goes on without them.
        if std::thread::current().name() == Some("main") {
            complain(&panic.to_string());
        }
    }));
    let place = update::place();
    let show = |app: &tauri::AppHandle| {
        let window = app.get_webview_window("main").expect("the window is in tauri.conf.json");
        let _ = window.show().and_then(|()| window.unminimize()).and_then(|()| window.set_focus());
    };
    let mut builder = tauri::Builder::default();
    // Two of these would write into the same games. One with a folder of its own is there for a trial.
    if std::env::var_os("SONA_HOME").is_none() {
        builder = builder.plugin(tauri_plugin_single_instance::init(move |app, _, _| show(app)));
    }
    builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(move |app| {
            app.manage(App::start()?);
            if let Some((place, window)) = place.zip(app.get_webview_window("main")) {
                update::move_to(&window, &place)?;
            }
            Ok(())
        })
        .on_window_event(models::on_event)
        .invoke_handler(tauri::generate_handler![
            show_window,
            choices::choices,
            choices::choose,
            update::renew,
            update::restart,
            watch::watch,
            games::games,
            games::picture,
            games::install,
            games::cancel,
            games::remove,
            games::name_folder,
            games::allow_writing,
            games::open,
            library::avatars,
            library::icon,
            library::read_avatar,
            library::add_opened,
            library::save_avatar,
            library::delete_avatar,
            library::settings,
            library::change_settings,
            models::pick_model,
            models::pick_picture,
            models::read_picture,
            models::open_model,
            models::models_in,
            models::model_picture,
            models::take_model,
            models::close_offer,
            models::read_opened,
            models::watch_drops,
            others::met,
            others::met_icon,
            others::report,
            others::keep_private,
            builds::cast,
            builds::equip,
            builds::stop_equipping,
            builds::name_programs,
            builds::ask_steam,
            builds::portrait,
            builds::hero_rest,
            builds::take_out,
            builds::build,
            builds::install_builds,
            builds::show_builds,
            builds::delete_stray,
            builds::convert_postal,
        ])
        .run(tauri::generate_context!())
        .expect("the window opens");
}

/// The page calls this once it has something to show, so that nobody sees an empty window. After an update, whoever does something
/// else by now is not disturbed.
#[tauri::command]
fn show_window(window: tauri::WebviewWindow) {
    // One that was minimized stays so, but without this it would not even be in the taskbar.
    let _ = window.show();
    if !update::is_after() {
        let _ = window.set_focus();
    }
}
