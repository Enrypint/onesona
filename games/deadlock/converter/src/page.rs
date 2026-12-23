//! The page where a player chooses an avatar, a hero and toggles. A small web server shows it, to this computer only.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sona::{Avatar, Package};
use sona_native::settings::Settings;

use crate::hero::Hero;
use crate::install::install;
use crate::tools::{Tools, is_game_running};
use crate::{Found, GAME, Step, avatars, build, read, take_portraits};

const TEXT: &str = "text/plain; charset=utf-8";
/// The page runs its own script only, and no other page can show it in a frame.
const HEADERS: &str = "Connection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n\
    Content-Security-Policy: default-src 'self'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; frame-ancestors 'none'\r\n";
/// The engine unpacks no more than this either.
const MAX_BYTES: u64 = 256 << 20;
const PORTRAITS: &str = "deadlock/portraits";
const RUSSIAN_NAMES: &str = "resource/localization/citadel_gc_hero_names/citadel_gc_hero_names_russian.txt";

struct Page {
    home: PathBuf,
    /// What an honest browser calls this server.
    host: String,
    /// Changes need it. Only the address that the program opens has it.
    token: String,
    job: Mutex<Job>,
}

#[derive(Clone, Deserialize, Serialize)]
struct Order {
    avatar: String,
    hero: String,
    toggles: Vec<String>,
}

/// The build that runs now, or the last one. `step` is None when nothing runs.
#[derive(Default, Serialize)]
struct Job {
    order: Option<Order>,
    #[serde(skip)]
    start: Option<Instant>,
    step: Option<usize>,
    error: Option<String>,
    file: Option<PathBuf>,
    installed: Option<Value>,
}

/// Serves the page until the program ends. `home` is Sona's folder for application data, and `ready` gets the address.
pub fn serve(home: &Path, ready: impl FnOnce(&str)) -> Result<()> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let host = listener.local_addr()?.to_string();
    let token = format!("{:016x}{:016x}", getrandom::u64()?, getrandom::u64()?);
    ready(&format!("http://{host}/#{token}"));
    let page = Arc::new(Page { home: home.into(), host, token, job: Mutex::default() });
    page.clone().take_pictures();
    for stream in listener.incoming().flatten() {
        let page = page.clone();
        thread::spawn(move || page.answer(stream).ok());
    }
    Ok(())
}

impl Page {
    fn answer(self: Arc<Self>, mut stream: TcpStream) -> Result<()> {
        stream.set_read_timeout(Some(Duration::from_secs(20)))?;
        let mut input = BufReader::new(stream.try_clone()?);
        let lines = input.by_ref().take(16 << 10).lines().map_while(Result::ok);
        let head: Vec<String> = lines.take_while(|line| !line.is_empty()).collect();
        let [method, path, _] = head.first().context("an empty request")?.split(' ').collect::<Vec<_>>()[..] else {
            return Ok(());
        };
        let header = |name: &str| {
            let mut headers = head.iter().filter_map(|line| line.split_once(':'));
            headers.find(|(known, _)| known.eq_ignore_ascii_case(name)).map(|(_, value)| value.trim())
        };
        // Other pages in the browser can reach this server too, under a name of their own or by guessing the port.
        let (status, kind, content) =
            if header("host") != Some(&self.host) || method == "POST" && header("x-token") != Some(&self.token) {
                (403, TEXT, "this address is for the page that Sona opened".into())
            } else {
                let length = header("content-length").and_then(|length| length.parse().ok()).unwrap_or(0).min(MAX_BYTES);
                let mut body = Vec::new();
                input.take(length).read_to_end(&mut body)?;
                self.route(method, path, &body)
            };
        write!(stream, "HTTP/1.1 {status} \r\nContent-Type: {kind}\r\nContent-Length: {}\r\n{HEADERS}\r\n", content.len())?;
        Ok(stream.write_all(&content)?)
    }

    fn route(self: Arc<Self>, method: &str, path: &str, body: &[u8]) -> (u16, &'static str, Vec<u8>) {
        let done = match (method, path) {
            ("GET", "/") => return (200, "text/html; charset=utf-8", include_bytes!("../page/index.html").into()),
            ("GET", "/icon.svg") => return (200, "image/svg+xml", include_bytes!("../../../../studio/public/icon.svg").into()),
            ("GET", "/latin.woff2") => return (200, "font/woff2", include_bytes!("../page/commissioner-latin.woff2").into()),
            ("GET", "/cyrillic.woff2") => {
                return (200, "font/woff2", include_bytes!("../page/commissioner-cyrillic.woff2").into());
            }
            ("GET", "/state") => self.state(),
            ("GET", "/heroes") => self.heroes(),
            ("GET", "/avatars") => Ok(self.avatars()),
            ("POST", "/avatars") => self.add(body),
            ("POST", "/tools") => self.name_tools(body),
            ("POST", "/build") => self.build(body),
            ("POST", "/install") => self.install(),
            _ => {
                let hero = Hero::all().ok().and_then(|all| all.into_iter().find(|hero| path == format!("/heroes/{}", hero.id)));
                let picture = hero.and_then(|hero| fs::read(self.picture(&hero)).ok());
                return picture.map_or((404, TEXT, "there is nothing here".into()), |picture| (200, "image/png", picture));
            }
        };
        let done = done.map(|value| (200, "application/json", value.to_string().into()));
        done.unwrap_or_else(|error| (400, TEXT, format!("{error:#}").into()))
    }

    fn job(&self) -> MutexGuard<'_, Job> {
        self.job.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn picture(&self, hero: &Hero) -> PathBuf {
        self.home.join(PORTRAITS).join(hero.picture()).with_extension("png")
    }

    fn has_pictures(&self) -> bool {
        Hero::all().is_ok_and(|heroes| heroes.iter().all(|hero| self.picture(hero).is_file()))
    }

    /// Fetches the portraits in the background, once.
    fn take_pictures(self: Arc<Self>) {
        thread::spawn(move || {
            self.has_pictures() || take_portraits(&Tools::load(&self.home), &self.home.join(PORTRAITS)).is_ok()
        });
    }

    fn state(&self) -> Result<Value> {
        let (tools, job) = (Tools::load(&self.home), self.job());
        let game = tools.citadel().ok().and_then(|citadel| Some(citadel.ancestors().nth(2)?.to_owned()));
        Ok(json!({
            "game": { "path": tools.game, "good": game.is_some(), "found": game },
            "viewer": { "path": tools.viewer, "good": tools.viewer().is_ok() },
            "csdk": { "path": tools.csdk, "good": tools.csdk().is_ok() },
            "pictures": self.has_pictures(),
            "job": *job,
            "seconds": job.start.map(|start| start.elapsed().as_secs()),
        }))
    }

    /// The heroes, with the names that the game has for them in Russian and the words its own search knows.
    fn heroes(&self) -> Result<Value> {
        let citadel = Tools::load(&self.home).citadel().unwrap_or_default();
        let names = fs::read_to_string(citadel.join(RUSSIAN_NAMES)).unwrap_or_default();
        let find = |key: &str| {
            let line = names.lines().find(|line| line.trim_start().starts_with(&format!("\"hero_{key}:n\"")))?;
            // `#|f|#` before a name tells its gender.
            line.split('"').nth(3)?.rsplit("|#").next()
        };
        let describe = |hero: Hero| {
            let (russian, words) = (find(&hero.code), find(&format!("{}_search", hero.code)));
            json!({ "id": hero.id, "name": hero.name, "russian": russian, "words": words })
        };
        Ok(Hero::all()?.into_iter().map(describe).collect())
    }

    /// The avatars, with what the player left on in other games.
    fn avatars(&self) -> Value {
        let settings = Settings::load(&self.home.join("settings.json"));
        let describe = |Found { path, manifest }| match manifest {
            Ok(avatar) => json!({
                "file": name(&path), "name": avatar.name, "authors": avatar.authors, "worn": settings.avatar == avatar.id,
                "toggles": avatar.toggles, "left": settings.toggles.get(&avatar.id),
            }),
            Err(error) => json!({ "file": name(&path), "name": name(&path), "error": error.root_cause().to_string() }),
        };
        let list: Vec<Value> = avatars(&self.home.join("avatars")).into_iter().map(describe).collect();
        json!({ "folder": self.home.join("avatars"), "list": list })
    }

    /// Keeps a dropped avatar. A newer version takes the place of the old one.
    fn add(&self, bytes: &[u8]) -> Result<Value> {
        let id = Avatar::load(&Package::unzip(bytes)?, GAME, 1)?.manifest.id;
        let folder = self.home.join("avatars");
        let is_same = |found: &Found| found.manifest.as_ref().is_ok_and(|avatar| avatar.id == id);
        let old = avatars(&folder).into_iter().find(is_same).map(|found| found.path);
        let plain = id.replace(|c: char| !c.is_ascii_alphanumeric() && c != '.', "_");
        let path = old.clone().unwrap_or_else(|| folder.join(plain + ".sona"));
        ensure!(old.is_some() == path.exists() && !path.is_dir(), "{} is in the way; move it first", path.display());
        fs::create_dir_all(&folder)?;
        fs::write(path.with_extension("tmp"), bytes)?;
        fs::rename(path.with_extension("tmp"), &path)?;
        Ok(json!(name(&path)))
    }

    fn name_tools(self: Arc<Self>, body: &[u8]) -> Result<Value> {
        Tools::default().renamed(serde_json::from_slice(body)?).save(&self.home)?;
        self.clone().take_pictures();
        self.state()
    }

    fn build(self: Arc<Self>, body: &[u8]) -> Result<Value> {
        let order: Order = serde_json::from_slice(body)?;
        let mut avatars = avatars(&self.home.join("avatars")).into_iter();
        let avatar = avatars.find(|found| name(&found.path) == order.avatar).context("this avatar is gone")?.path;
        let hero = Hero::find(&order.hero)?;
        let output = self.home.join(format!("deadlock/{}_{}_dir.vpk", name(&avatar.with_extension("")), hero.id));
        let mut job = self.job();
        ensure!(job.step.is_none(), "a build is running already");
        *job = Job { order: Some(order.clone()), start: Some(Instant::now()), step: Some(0), ..Job::default() };
        let page = self.clone();
        thread::spawn(move || {
            let mut progress = |step: Step| page.job().step = Some(step as usize);
            let work = || build(&Tools::load(&page.home), &read(&avatar)?, &hero, Some(&order.toggles), &output, &mut progress);
            let result = catch_unwind(AssertUnwindSafe(work));
            let mut job = page.job();
            job.step = None;
            match result.unwrap_or_else(|_| Err(anyhow!("the converter crashed on this avatar"))) {
                Ok(()) => job.file = Some(output),
                Err(error) => job.error = Some(format!("{error:#}")),
            }
        });
        Ok(Value::Null)
    }

    /// Installs what was built last. The page never names a file.
    fn install(&self) -> Result<Value> {
        let mut job = self.job();
        let file = job.file.as_ref().filter(|_| job.installed.is_none()).context("there is nothing new to install")?;
        if is_game_running() {
            return Ok(json!("running"));
        }
        let done = install(&Tools::load(&self.home), file)?;
        let rivals: Value = done.rivals.iter().map(|rival| json!({ "file": name(rival), "loses": done.wins(rival) })).collect();
        job.installed = Some(json!({ "file": done.file, "rivals": rivals, "searched": done.is_searched }));
        Ok(Value::Null)
    }
}

fn name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}
