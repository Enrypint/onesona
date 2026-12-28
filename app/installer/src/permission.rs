//! Lets the player write into one folder that Windows protects. Windows itself asks before, and only its own `icacls` gets
//! more rights, never this program.

use std::path::Path;

use crate::{Result, Trouble};

/// Makes Windows ask and start a program as administrator. Tests change folders of their own, for which nobody has to be asked.
#[cfg(windows)]
const VERB: &str = if cfg!(test) { "open" } else { "runas" };

/// Whether this program may put files into a folder.
#[cfg(windows)]
pub fn may_write(folder: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_ADD_FILE: u32 = 2;
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    // Opening the folder for that purpose writes nothing.
    std::fs::OpenOptions::new().access_mode(FILE_ADD_FILE).custom_flags(FILE_FLAG_BACKUP_SEMANTICS).open(folder).is_ok()
}

/// There is nothing to ask for elsewhere. If the player may not write there, the installation says so.
#[cfg(not(windows))]
pub fn may_write(_: &Path) -> bool {
    true
}

/// Only Windows can be asked.
#[cfg(not(windows))]
pub fn give(folder: &Path) -> Result<()> {
    Err(Trouble::Forbidden { folder: folder.to_owned() })
}

#[cfg(not(windows))]
pub fn take_back(folder: &Path) -> Result<()> {
    give(folder)
}

#[cfg(windows)]
pub fn give(folder: &Path) -> Result<()> {
    change(folder, |player| format!("/grant *{player}:(OI)(CI)M"))
}

#[cfg(windows)]
pub fn take_back(folder: &Path) -> Result<()> {
    change(folder, |player| format!("/remove:g *{player}"))
}

#[cfg(windows)]
fn change(folder: &Path, option: impl Fn(&str) -> String) -> Result<()> {
    let text = folder.to_string_lossy();
    let text = text.trim_end_matches(['\\', '/']);
    // `C:\` or `C:\Program Files` are never the folder of a game.
    if folder.components().count() < 4 || text.contains('"') {
        return Err(Trouble::WrongFolder);
    }
    let failed = |reason: &str| Trouble::failed(text, reason);
    let system =
        std::env::var_os("SystemRoot").map(|root| Path::new(&root).join("System32")).ok_or(failed("no Windows folder"))?;
    let player = player(&system).ok_or(failed("Windows does not say who you are"))?;
    let code = run_as_administrator(&system.join("icacls.exe"), &format!("\"{text}\" {}", option(&player)))?;
    if code == 0 { Ok(()) } else { Err(failed(&format!("icacls ended with {code}"))) }
}

/// The player's own number in Windows, which stays right when somebody else types the administrator's password.
#[cfg(windows)]
fn player(system: &Path) -> Option<String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut command = std::process::Command::new(system.join("whoami.exe"));
    let output = command.args(["/user", "/fo", "csv", "/nh"]).creation_flags(CREATE_NO_WINDOW).output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let number = text.trim().rsplit(',').next()?.trim_matches('"').to_owned();
    let is_number = number.starts_with("S-1-") && number.chars().all(|c| c.is_ascii_digit() || c == '-' || c == 'S');
    is_number.then_some(number)
}

/// Starts a program with Windows' own question and waits for it.
#[cfg(windows)]
fn run_as_administrator(program: &Path, arguments: &str) -> Result<u32> {
    use std::os::windows::ffi::OsStrExt;

    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, GetLastError};
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject};
    use windows_sys::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

    let wide = |text: &std::ffi::OsStr| text.encode_wide().chain([0]).collect::<Vec<u16>>();
    let (verb, file, parameters) = (wide(VERB.as_ref()), wide(program.as_os_str()), wide(arguments.as_ref()));
    let mut request = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: verb.as_ptr(),
        lpFile: file.as_ptr(),
        lpParameters: parameters.as_ptr(),
        nShow: SW_HIDE,
        ..Default::default()
    };
    // SAFETY: the texts live until the call returns, and the process is closed after its end.
    unsafe {
        if ShellExecuteExW(&mut request) == 0 {
            return Err(match GetLastError() {
                ERROR_CANCELLED => Trouble::Cancelled,
                error => Trouble::failed(program.display(), std::io::Error::from_raw_os_error(error as i32)),
            });
        }
        let mut code = 0;
        WaitForSingleObject(request.hProcess, INFINITE);
        GetExitCodeProcess(request.hProcess, &mut code);
        CloseHandle(request.hProcess);
        Ok(code)
    }
}
