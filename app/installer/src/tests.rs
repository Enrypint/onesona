//! Installs into stand-in games in a temporary folder and compares every file with what was there before.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use tempfile::TempDir;
use zip::{ZipWriter, write::SimpleFileOptions};

use crate::change::Change;
use crate::computer::Place;
use crate::game::{Download, Game, Line, Loader, Pack, describe, loaders};
use crate::record::{Record, hash};
use crate::{Computer, Consent, Installer, LoaderState, Need, State, Store, Trouble};

const YES: Consent = Consent { replace: true };
const NO: Consent = Consent { replace: false };

const BONK: &str = r#"{ "name": "Bonk", "has": ["Bonk.exe"], "runs": ["Bonk.exe"], "loaders": ["loader"], "engine": "Mods/Sona",
    "made": ["Config/Sona_*"], "leaves": ["Config/sona.cfg"], "open": { "en": "", "ru": "" } }"#;
const HEROES: &str = r#"{ "name": "Heroes", "has": ["Heroes.exe"], "runs": ["Heroes.exe"], "builds": true, "made": ["game/onesona"],
    "line": { "file": "game/info.gi", "first_in": "SearchPaths", "text": "Game onesona", "with": ["Mod game"] },
    "open": { "en": "", "ru": "" } }"#;
const INFO: &[u8] = b"// \xc8\xe3\xf0\xe0\nSearchPaths\n{\n\tGame addons\n\tGame game\n}\n";
const ZOMBIES: &str = r#"{ "name": "Zombies", "has": ["Zombies.exe"], "loaders": ["agent"], "to": "{home}/Zombies",
    "open": { "en": "", "ru": "" } }"#;

fn archive(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in files {
        writer.start_file(*name, SimpleFileOptions::default()).unwrap();
        writer.write_all(bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

/// The program's own files. `version` is their content.
fn pack(version: &[u8], more: &[(&str, &[u8])]) -> Pack {
    let files: [(&str, &[u8]); 8] = [
        ("heroes/install.json", HEROES.as_bytes()),
        ("sona_native.dll", version),
        ("bonk/install.json", BONK.as_bytes()),
        ("bonk/files/Mods/Sona/Bonk.dll", version),
        ("zombies/install.json", ZOMBIES.as_bytes()),
        ("zombies/files/mods/Sona/mod.info", version),
        ("avatars/pip.sona", b"Pip"),
        ("avatars/rusk.sona", b"Rusk"),
    ];
    Pack::read(archive(&[&files, more].concat()), false).unwrap()
}

/// A library that tells its version as Windows' libraries do.
fn library(version: &str) -> Vec<u8> {
    format!("ProductVersion\0{version}\0").encode_utf16().flat_map(u16::to_le_bytes).collect()
}

fn place(store: Store, folder: PathBuf) -> Place {
    Place { store, app: None, folder, windows: None }
}

struct Stand {
    folder: TempDir,
    installer: Installer,
}

impl Stand {
    /// Two games on a stand-in computer, and two loaders that were downloaded before.
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let at = |path: &str| folder.path().join(path);
        for (path, text) in [
            ("games/Bonk/Bonk.exe", "game"),
            ("games/Bonk/Config/graphics.cfg", "high"),
            ("games/Zombies/Zombies.exe", "game"),
            ("games/Zombies/start.json", "{\r\n\t\"vmArgs\": [\r\n\t\t\"-Xmx1g\"\r\n\t]\r\n}\r\n"),
        ] {
            fs::create_dir_all(at(path).parent().unwrap()).unwrap();
            fs::write(at(path), text).unwrap();
        }
        fs::create_dir_all(at("home")).unwrap();
        let computer = Computer {
            home: at("home"),
            appdata: at("home/AppData"),
            sona: at("sona"),
            steam: None,
            places: ["Bonk", "Zombies"].map(|name| place(Store::Gog, at("games").join(name))).into(),
            running: Vec::new(),
            steam_runs: Vec::new(),
            is_linux: false,
            inner: Default::default(),
        };
        let mut installer = Installer::new(pack(b"one", &[]), computer, IndexMap::new());

        let loader = Loader {
            name: "Loader".into(),
            version: "2.0".into(),
            page: String::new(),
            files: Vec::new(),
            writes: Vec::new(),
            proof: "Loader/core.dll".into(),
            least: Some("2.0".into()),
            line: None,
            poses_as: None,
            json: None,
            mods: vec!["Mods".into()],
            leaves: vec!["Loader".into(), "Config/loader.cfg".into(), "Mods/".into()],
            room: 0,
            skip: Vec::new(),
        };
        let content =
            archive(&[("Pack/Loader/core.dll", &library("2.0")), ("Pack/start.dll", b"start"), ("README.md", b"read me")]);
        let line = Line {
            file: "start.json".into(),
            text: "\"-agent\",".into(),
            below: Some("\"vmArgs\": [".into()),
            ..Line::default()
        };
        let agent =
            Loader { files: vec![keep(&at("sona"), b"agent", None)], proof: "agent.jar".into(), least: None, ..loader.clone() };
        let agent = Loader { line: Some(line), mods: Vec::new(), leaves: Vec::new(), ..agent };
        let loader = Loader { files: vec![keep(&at("sona"), &content, Some("Pack/"))], ..loader };
        installer.loaders = [("loader".to_owned(), loader), ("agent".to_owned(), agent)].into();
        Self { folder, installer }
    }

    fn at(&self, path: &str) -> PathBuf {
        self.folder.path().join(path)
    }

    fn put(&self, path: &str, bytes: &[u8]) {
        fs::create_dir_all(self.at(path).parent().unwrap()).unwrap();
        fs::write(self.at(path), bytes).unwrap();
    }

    fn game(&self, id: &str) -> &Game {
        self.installer.pack.game(id).unwrap()
    }

    fn state(&self, id: &str) -> State {
        self.installer.status_of(self.game(id)).unwrap().state
    }

    fn install(&self, id: &str, consent: Consent) -> Result<(), Trouble> {
        self.installer.install(id, consent, &mut |_| true)
    }

    /// Every file and folder below the games and the player's folder.
    fn snapshot(&self) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
        let (mut found, mut folders) = (BTreeMap::new(), vec![self.at("games"), self.at("home")]);
        while let Some(folder) = folders.pop() {
            for path in fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path()) {
                let bytes = path.is_file().then(|| fs::read(&path).unwrap());
                if bytes.is_none() {
                    folders.push(path.clone());
                }
                found.insert(path, bytes);
            }
        }
        found
    }
}

/// Puts a file where downloads are kept, so that nothing is downloaded.
fn keep(sona: &Path, bytes: &[u8], unpack: Option<&str>) -> Download {
    fs::create_dir_all(sona.join("downloads")).unwrap();
    fs::write(sona.join("downloads").join(hash(bytes)), bytes).unwrap();
    Download {
        name: None,
        url: "https://example.com/agent.jar".into(),
        size: bytes.len() as u64,
        sha256: hash(bytes),
        to: String::new(),
        unpack: unpack.map(str::to_owned),
    }
}

#[test]
fn installs_and_leaves_no_trace() {
    let stand = Stand::new();
    let before = stand.snapshot();
    assert_eq!(stand.state("bonk"), State::Without);
    stand.install("bonk", NO).unwrap();
    assert_eq!(stand.state("bonk"), State::Ready);
    assert_eq!(fs::read(stand.at("games/Bonk/Mods/Sona/sona_native.dll")).unwrap(), b"one");
    assert_eq!(fs::read(stand.at("games/Bonk/start.dll")).unwrap(), b"start");
    assert!(!stand.at("games/Bonk/README.md").exists());

    // The game runs once: the loader and the mod write files of their own.
    stand.put("games/Bonk/Loader/log.txt", b"hello");
    stand.put("games/Bonk/Config/loader.cfg", b"made by the loader");
    stand.put("games/Bonk/Config/sona.cfg", b"key = F7");
    stand.put("games/Bonk/Config/Sona_pip/model.dat", b"made out of an avatar");
    assert_eq!(stand.state("bonk"), State::Ready);
    let takeout = stand.installer.remove("bonk", true).unwrap();
    assert!(takeout.changed.is_empty() && takeout.shared_with.is_empty());
    assert_eq!(stand.snapshot(), before);
    assert!(!stand.at("sona/installed/bonk.json").exists());
    assert_eq!(stand.state("bonk"), State::Without);
}

#[test]
fn keeps_the_settings_of_the_mod_unless_told() {
    let stand = Stand::new();
    stand.install("bonk", NO).unwrap();
    stand.put("games/Bonk/Config/sona.cfg", b"key = F7");
    assert_eq!(stand.installer.status_of(stand.game("bonk")).unwrap().leaves, ["Config/sona.cfg"]);
    stand.installer.remove("bonk", false).unwrap();
    assert_eq!(fs::read(stand.at("games/Bonk/Config/sona.cfg")).unwrap(), b"key = F7");
}

#[test]
fn adds_a_line_and_takes_it_out() {
    let stand = Stand::new();
    let before = stand.snapshot();
    stand.install("zombies", NO).unwrap();
    assert_eq!(stand.state("zombies"), State::Ready);
    let text = fs::read_to_string(stand.at("games/Zombies/start.json")).unwrap();
    assert_eq!(text, "{\r\n\t\"vmArgs\": [\r\n\t\t\"-agent\",\r\n\t\t\"-Xmx1g\"\r\n\t]\r\n}\r\n");
    assert!(stand.at("home/Zombies/mods/Sona/mod.info").is_file());

    // An update of the game writes the file anew.
    stand.put("games/Zombies/start.json", b"{\r\n\t\"vmArgs\": [\r\n\t\t\"-Xmx2g\"\r\n\t]\r\n}\r\n");
    assert_eq!(stand.state("zombies"), State::Broken);
    stand.install("zombies", NO).unwrap();
    assert_eq!(stand.state("zombies"), State::Ready);
    stand.installer.remove("zombies", false).unwrap();
    let mut before = before;
    before.insert(stand.at("games/Zombies/start.json"), Some(b"{\r\n\t\"vmArgs\": [\r\n\t\t\"-Xmx2g\"\r\n\t]\r\n}\r\n".into()));
    assert_eq!(stand.snapshot(), before);
}

#[test]
fn shows_builds_by_a_line_that_updates_take_out() {
    let mut stand = Stand::new();
    stand.put("games/Heroes/Heroes.exe", b"game");
    stand.put("games/Heroes/game/info.gi", INFO);
    stand.installer.name("heroes", &stand.at("games/Heroes")).unwrap();
    let info = stand.at("games/Heroes/game/info.gi");
    let before = stand.snapshot();
    let status = stand.installer.status_of(stand.game("heroes")).unwrap();
    assert!(status.only_builds && status.state == State::Without);

    // The first avatar is there, and the game is told where. A player who protects the file keeps it protected.
    stand.put("games/Heroes/game/onesona/pak01_dir.vpk", b"Pip");
    assert_eq!(stand.state("heroes"), State::Broken);
    let mut rights = fs::metadata(&info).unwrap().permissions();
    rights.set_readonly(true);
    fs::set_permissions(&info, rights.clone()).unwrap();
    stand.install("heroes", NO).unwrap();
    assert_eq!(stand.state("heroes"), State::Ready);
    let with_line = [&INFO[..22], b"\tMod game\n\tGame onesona\n", &INFO[22..]].concat();
    assert_eq!(fs::read(&info).unwrap(), with_line);
    assert!(fs::metadata(&info).unwrap().permissions().readonly());
    #[allow(clippy::permissions_set_readonly_false)]
    rights.set_readonly(false);
    fs::set_permissions(&info, rights).unwrap();

    fs::write(&info, INFO).unwrap();
    assert_eq!(stand.state("heroes"), State::Broken);
    stand.installer.show_builds("heroes", true).unwrap();
    assert_eq!(fs::read(&info).unwrap(), with_line);

    // Switched off, the missing line is no fault.
    stand.installer.show_builds("heroes", false).unwrap();
    assert!(!String::from_utf8_lossy(&fs::read(&info).unwrap()).contains("onesona"));
    assert_eq!(stand.state("heroes"), State::Ready);
    assert!(stand.installer.status_of(stand.game("heroes")).unwrap().is_off);
    stand.installer.show_builds("heroes", true).unwrap();
    assert!(!stand.installer.status_of(stand.game("heroes")).unwrap().is_off);

    fs::write(&info, "nothing").unwrap();
    assert!(matches!(stand.install("heroes", NO), Err(Trouble::Damaged { .. })));
    fs::remove_file(&info).unwrap();
    assert!(matches!(stand.install("heroes", NO), Err(Trouble::Damaged { .. })));

    fs::write(&info, INFO).unwrap();
    stand.install("heroes", NO).unwrap();
    stand.installer.remove("heroes", false).unwrap();
    assert_eq!(stand.snapshot(), before);
}

#[test]
fn updates_only_what_is_as_it_was_left() {
    let mut stand = Stand::new();
    stand.installer.pack = pack(b"one", &[("bonk/files/Mods/Sona/old.dll", b"old")]);
    let before = stand.snapshot();
    stand.install("bonk", NO).unwrap();
    stand.installer.pack = pack(b"two", &[("bonk/files/Mods/Sona/new.dll", b"new")]);
    assert_eq!(stand.state("bonk"), State::Old);
    stand.install("bonk", NO).unwrap();
    assert_eq!(stand.state("bonk"), State::Ready);
    assert_eq!(fs::read(stand.at("games/Bonk/Mods/Sona/Bonk.dll")).unwrap(), b"two");
    assert!(!stand.at("games/Bonk/Mods/Sona/old.dll").exists());

    // Somebody changed a file since, so the player has to say yes, and removing leaves it alone.
    stand.put("games/Bonk/Mods/Sona/Bonk.dll", b"changed");
    let Err(Trouble::Foreign { files }) = stand.install("bonk", NO) else { panic!("it has to ask") };
    assert_eq!(files, ["Mods/Sona/Bonk.dll"]);
    assert_eq!(stand.installer.remove("bonk", false).unwrap().changed, ["Mods/Sona/Bonk.dll"]);
    fs::remove_file(stand.at("games/Bonk/Mods/Sona/Bonk.dll")).unwrap();
    fs::remove_dir(stand.at("games/Bonk/Mods/Sona")).unwrap();
    fs::remove_dir(stand.at("games/Bonk/Mods")).unwrap();
    assert_eq!(stand.snapshot(), before);
}

#[test]
fn leaves_the_mod_of_a_newer_program_alone() {
    let mut stand = Stand::new();
    stand.install("bonk", NO).unwrap();
    stand.installer.pack = pack(b"another", &[]);
    assert_eq!(stand.state("bonk"), State::Old);
    let file = stand.at("sona/installed/bonk.json");
    let mut record = Record::load(&file).unwrap().unwrap();
    record.version = "999.0.0".to_owned();
    record.save(&file).unwrap();
    assert_eq!(stand.state("bonk"), State::Ready);
}

#[test]
fn keeps_the_samples_new_and_the_players_changes() {
    let mut stand = Stand::new();
    let _ = fs::remove_dir_all(stand.at("sona/avatars"));
    let mut known = IndexMap::new();
    stand.installer.welcome(&mut known).unwrap();
    assert_eq!(fs::read(stand.at("sona/avatars/pip.sona")).unwrap(), b"Pip");
    assert_eq!(known.len(), 2);

    let next =
        |pip: &[u8], rusk: &[u8]| Pack::read(archive(&[("avatars/pip.sona", pip), ("avatars/rusk.sona", rusk)]), false).unwrap();
    stand.put("sona/avatars/rusk.sona", b"my Rusk");
    stand.installer.pack = next(b"Pip 2", b"Rusk 2");
    stand.installer.welcome(&mut known).unwrap();
    assert_eq!(fs::read(stand.at("sona/avatars/pip.sona")).unwrap(), b"Pip 2");
    assert_eq!(fs::read(stand.at("sona/avatars/rusk.sona")).unwrap(), b"my Rusk");

    fs::remove_file(stand.at("sona/avatars/pip.sona")).unwrap();
    stand.installer.pack = next(b"Pip 3", b"Rusk 3");
    stand.installer.welcome(&mut known).unwrap();
    assert!(!stand.at("sona/avatars/pip.sona").exists());
}

#[test]
fn lets_a_loader_stay_for_other_mods() {
    let stand = Stand::new();
    stand.install("bonk", NO).unwrap();
    stand.put("games/Bonk/Mods/Other.dll", b"other");
    let status = stand.installer.status_of(stand.game("bonk")).unwrap();
    assert_eq!(status.loaders[0].shared_with, ["Mods/Other.dll"]);
    assert_eq!(stand.installer.remove("bonk", false).unwrap().shared_with, ["Mods/Other.dll"]);
    assert!(stand.at("games/Bonk/Loader/core.dll").is_file() && !stand.at("games/Bonk/Mods/Sona").exists());
    assert_eq!(stand.state("bonk"), State::Without);

    // Once the other mod is gone, the loader still counts as ours.
    fs::remove_file(stand.at("games/Bonk/Mods/Other.dll")).unwrap();
    stand.install("bonk", NO).unwrap();
    stand.installer.remove("bonk", false).unwrap();
    assert!(!stand.at("games/Bonk/Loader").exists());
}

#[test]
fn never_takes_a_loader_that_was_there_before() {
    let stand = Stand::new();
    stand.put("games/Bonk/Loader/core.dll", &library("2.5"));
    let before = stand.snapshot();
    stand.install("bonk", NO).unwrap();
    assert_eq!(stand.state("bonk"), State::Ready);
    assert!(!stand.at("games/Bonk/start.dll").exists());
    stand.installer.remove("bonk", false).unwrap();
    assert_eq!(stand.snapshot(), before);
}

#[test]
fn gives_an_old_loader_back() {
    let stand = Stand::new();
    stand.put("games/Bonk/Loader/core.dll", &library("1.4"));
    let before = stand.snapshot();
    let status = stand.installer.status_of(stand.game("bonk")).unwrap();
    assert_eq!((status.loaders[0].state, status.loaders[0].found.as_deref()), (LoaderState::TooOld, Some("1.4")));
    assert!(matches!(stand.install("bonk", NO), Err(Trouble::Foreign { .. })));
    assert_eq!(stand.snapshot(), before);
    stand.install("bonk", YES).unwrap();
    assert_eq!(fs::read(stand.at("games/Bonk/Loader/core.dll")).unwrap(), library("2.0"));
    stand.installer.remove("bonk", false).unwrap();
    assert_eq!(stand.snapshot(), before);
}

#[test]
fn takes_over_what_was_unpacked_by_hand() {
    let stand = Stand::new();
    stand.put("games/Bonk/Loader/core.dll", &library("2.0"));
    let before = stand.snapshot();
    for name in ["Bonk.dll", "sona_native.dll"] {
        stand.put(&format!("games/Bonk/Mods/Sona/{name}"), b"one");
    }
    assert_eq!(stand.state("bonk"), State::Ready);
    stand.installer.remove("bonk", false).unwrap();
    assert_eq!(stand.snapshot(), before);
}

#[test]
fn a_failure_changes_nothing() {
    let stand = Stand::new();
    // A folder with the name of a file stops the installation half way.
    fs::create_dir_all(stand.at("games/Bonk/Mods/Sona/sona_native.dll/inner")).unwrap();
    let before = stand.snapshot();
    stand.install("bonk", YES).unwrap_err();
    assert_eq!(stand.snapshot(), before);
    assert!(!stand.at("sona/installed/bonk.json").exists());
}

#[test]
fn undoes_what_was_cut_off() {
    let mut stand = Stand::new();
    stand.put("games/Bonk/Loader/core.dll", &library("1.4"));
    stand.install("bonk", YES).unwrap();
    let before = stand.snapshot();
    let old = fs::read(stand.at("sona/installed/bonk.json")).unwrap();
    stand.installer.pack = pack(b"two", &[("bonk/files/Mods/Sona/deep/new.dll", b"new")]);

    for most in 0..=3 {
        let file = stand.at("sona/installed/bonk.json");
        let record = Record::load(&file).unwrap();
        let folder = stand.at("games/Bonk");
        let wanted = stand.installer.mod_files(stand.game("bonk"), &folder).unwrap();
        let change = Change::plan(&file, &folder, record, wanted, NO).unwrap();
        change.prepare().unwrap();
        change.write_all(most).unwrap();
        // The next start of the program finds the unfinished record.
        stand.installer.recover();
        assert_eq!(stand.snapshot(), before, "after {most} files");
        assert_eq!(fs::read(&file).unwrap(), old);
    }
    stand.installer.remove("bonk", false).unwrap();
    assert_eq!(fs::read(stand.at("games/Bonk/Loader/core.dll")).unwrap(), library("1.4"));
}

#[test]
#[cfg(windows)]
fn undoes_later_when_a_file_is_open() {
    use std::os::windows::fs::OpenOptionsExt;
    let mut stand = Stand::new();
    stand.install("bonk", YES).unwrap();
    let before = stand.snapshot();
    stand.installer.pack = pack(b"two", &[]);

    let file = stand.at("sona/installed/bonk.json");
    let wanted = stand.installer.mod_files(stand.game("bonk"), &stand.at("games/Bonk")).unwrap();
    let change = Change::plan(&file, &stand.at("games/Bonk"), Record::load(&file).unwrap(), wanted, NO).unwrap();
    change.prepare().unwrap();
    change.write_all(2).unwrap();
    // The game has a file open, so nobody can replace it. Reading still works.
    let open = fs::OpenOptions::new().read(true).share_mode(1).open(stand.at("games/Bonk/Mods/Sona/Bonk.dll")).unwrap();
    stand.installer.recover();
    assert_eq!(stand.state("bonk"), State::Broken);
    stand.installer.remove("bonk", false).unwrap_err();
    drop(open);
    stand.installer.recover();
    assert_eq!(stand.snapshot(), before);
    assert_eq!(stand.state("bonk"), State::Old);
}

#[test]
#[cfg(windows)]
fn opens_a_protected_folder_and_protects_it_again() {
    // Whoever may restore files, such as the administrator that runs the tests on GitHub, gets past every protection.
    let whoami = Path::new(&std::env::var_os("SystemRoot").unwrap()).join("System32/whoami.exe");
    let rights = std::process::Command::new(whoami).arg("/priv").output().unwrap().stdout;
    if String::from_utf8_lossy(&rights).contains("SeRestorePrivilege") {
        return;
    }
    let stand = Stand::new();
    let folder = stand.at("games/Bonk");
    let icacls = |options: &[&str]| {
        let output = std::process::Command::new("icacls").arg(&folder).args(options).output().unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        output.stdout
    };
    // Everybody may read here and nobody may write.
    icacls(&["/inheritance:r", "/grant:r", "*S-1-1-0:(OI)(CI)RX"]);
    let before = icacls(&[]);
    assert!(!stand.installer.status_of(stand.game("bonk")).unwrap().is_writable);
    assert!(matches!(stand.install("bonk", NO), Err(Trouble::Forbidden { .. })));

    stand.installer.allow_writing("bonk").unwrap();
    let status = stand.installer.status_of(stand.game("bonk")).unwrap();
    assert!(status.is_writable && status.was_allowed);
    stand.install("bonk", NO).unwrap();
    assert_eq!(stand.state("bonk"), State::Ready);
    stand.installer.remove("bonk", false).unwrap();

    stand.installer.forbid_writing("bonk").unwrap();
    let status = stand.installer.status_of(stand.game("bonk")).unwrap();
    assert!(!status.is_writable && !status.was_allowed);
    assert_eq!(icacls(&[]), before);
    assert!(!stand.at("sona/installed/bonk.json").exists());
    icacls(&["/reset", "/t"]);
}

#[test]
fn waits_until_the_game_is_closed() {
    let mut stand = Stand::new();
    stand.installer.computer.running = vec!["bonk.exe".into()];
    assert!(matches!(stand.install("bonk", YES), Err(Trouble::Running)));
    assert!(matches!(stand.installer.remove("bonk", false), Err(Trouble::Running)));
}

#[test]
fn refuses_a_download_that_changed() {
    let mut stand = Stand::new();
    let loader = &mut stand.installer.loaders["loader"];
    fs::write(stand.folder.path().join("sona/downloads").join(&loader.files[0].sha256), b"something else").unwrap();
    // Nothing answers there, and plain HTTP would not be asked anyway.
    loader.files[0].url = "http://localhost:9/loader.zip".into();
    let before = stand.snapshot();
    assert!(matches!(stand.install("bonk", YES), Err(Trouble::Offline { .. })));
    assert_eq!(stand.snapshot(), before);
}

#[test]
fn finds_a_game_in_a_collection() {
    let mut stand = Stand::new();
    stand.installer.computer.places = vec![place(Store::Windows, stand.at("games"))];
    let status = stand.installer.status_of(stand.game("bonk")).unwrap();
    assert_eq!((status.folder, status.store), (Some(stand.at("games/Bonk")), Some(Store::Windows)));
}

#[test]
fn finds_a_named_folder_one_level_down() {
    let mut stand = Stand::new();
    stand.installer.computer.places.clear();
    assert_eq!(stand.state("bonk"), State::NotFound);
    assert!(matches!(stand.installer.name("bonk", &stand.at("home")), Err(Trouble::WrongFolder)));
    let games = stand.at("games");
    stand.installer.name("bonk", &games).unwrap();
    let status = stand.installer.status_of(stand.game("bonk")).unwrap();
    assert_eq!((status.state, status.store), (State::Without, Some(Store::Named)));
    assert_eq!(status.folder, Some(stand.at("games/Bonk")));
}

/// A loader can be a mod itself, as Fabric API is. It does not keep itself alive.
#[test]
fn a_game_of_builds_only_has_nothing_to_install() {
    let mut stand = Stand::new();
    let doll = br#"{ "name": "Doll", "has": ["Doll.exe"], "builds": true, "made": ["mods/sona_*.pak"], "open": { "en": "", "ru": "" } }"#;
    stand.installer.pack = pack(b"one", &[("doll/install.json", doll)]);
    stand.put("games/Doll/Doll.exe", b"game");
    let before = stand.snapshot();
    let games = stand.at("games/Doll");
    stand.installer.name("doll", &games).unwrap();
    assert!(stand.installer.status_of(stand.game("doll")).unwrap().only_builds);
    assert_eq!(stand.state("doll"), State::Without);

    // One avatar has a name that only its record knows. The folder is new, too.
    let mods = stand.at("games/Doll/mods");
    for (name, folder) in [("sona_ann.pak", Some(mods.clone())), ("pak07.pak", None)] {
        stand.put(&format!("games/Doll/mods/{name}"), b"avatar");
        stand.installer.note_avatar("doll", &mods.join(name), folder).unwrap();
        assert_eq!(stand.state("doll"), State::Ready);
    }
    stand.installer.remove("doll", false).unwrap();
    assert_eq!(stand.snapshot(), before);
    assert_eq!(stand.state("doll"), State::Without);
}

#[test]
fn a_loader_among_the_mods_goes_too() {
    let mut stand = Stand::new();
    let api = keep(&stand.at("sona"), b"api", None);
    let loader = &mut stand.installer.loaders["loader"];
    loader.files = vec![Download { url: "https://example.com/api.jar".into(), to: "Mods".into(), ..api }];
    (loader.proof, loader.least) = ("Mods/api*.jar".into(), None);
    let before = stand.snapshot();
    stand.install("bonk", NO).unwrap();
    assert!(stand.at("games/Bonk/Mods/api.jar").is_file());
    assert!(stand.installer.remove("bonk", false).unwrap().shared_with.is_empty());
    assert_eq!(stand.snapshot(), before);
}

#[test]
fn follows_a_launcher_that_keeps_versions_apart() {
    let mut stand = Stand::new();
    let api = keep(&stand.at("sona"), b"api", None);
    let loader = &mut stand.installer.loaders["loader"];
    loader.files = vec![Download { url: "https://example.com/api.jar".into(), to: "Mods".into(), ..api }];
    (loader.proof, loader.least) = ("Mods/api*.jar".into(), None);
    let bonk = stand.installer.pack.games.iter_mut().find(|game| game.id == "bonk").unwrap();
    bonk.apart = serde_json::from_str(
        r#"{ "what": "Mods", "settings": ["../launcher.cfg"], "folder": "dir", "key": "apart", "to": { "version": "home/{version}" },
             "versions": "Versions/*-7" }"#,
    )
    .unwrap();
    stand.put("games/Bonk/Versions/loader-7/loader.json", b"{}");
    let own = "games/Bonk/home/loader-7/Mods";
    let setting = |folder: PathBuf, way: &str| {
        let folder = folder.to_string_lossy().replace('\\', "\\\\").replace(':', "\\:");
        stand.put("games/launcher.cfg", format!("dir={folder}\r\napart={way}\r\n").as_bytes());
    };

    // Settings for another folder say nothing about this one.
    setting(stand.at("games/Zombies"), "version");
    let before = stand.snapshot();
    stand.install("bonk", NO).unwrap();
    assert!(stand.state("bonk") == State::Ready && !stand.at(own).exists());

    setting(stand.at("games/Bonk"), "none");
    assert_eq!(stand.state("bonk"), State::Ready);
    setting(stand.at("games/Bonk"), "version");
    assert_eq!(stand.state("bonk"), State::Old, "nothing is where the launcher runs the game");

    // The player had put an older one there by hand.
    stand.put(&format!("{own}/Sona/Bonk.dll"), b"older");
    let status = stand.installer.status_of(stand.game("bonk")).unwrap();
    assert_eq!(status.foreign, ["home/loader-7/Mods/Sona/Bonk.dll"]);
    stand.install("bonk", YES).unwrap();
    assert_eq!(stand.state("bonk"), State::Ready);
    for (file, bytes) in [("Sona/Bonk.dll", b"one"), ("api.jar", b"api")] {
        assert_eq!(fs::read(stand.at(own).join(file)).unwrap(), bytes);
        assert_eq!(fs::read(stand.at("games/Bonk/Mods").join(file)).unwrap(), bytes);
    }

    assert!(stand.installer.remove("bonk", false).unwrap().shared_with.is_empty());
    fs::remove_dir_all(stand.at("games/Bonk/home")).unwrap();
    setting(stand.at("games/Zombies"), "version");
    assert_eq!(stand.snapshot(), before);
}

/// The settings of a Windows of Proton, as Wine writes them.
const REGISTRY: &str = "WINE REGISTRY Version 2\n\n#arch=win64\n\n[Software\\\\Wine\\\\DllOverrides] 1798252490\n#time=1dd94e1ae689f4e\n\
    \"atl100\"=\"native,builtin\"\n\n[Software\\\\Wine\\\\Fonts] 1798252490\n\"Codepages\"=\"1252,437\"\n";
const RULE: &str = "\"winhttp\"=\"native,builtin\"\n";

/// Bonk on Linux, where Steam runs it with Proton.
fn on_linux() -> Stand {
    let mut stand = Stand::new();
    let windows = stand.at("home/steamapps/compatdata/7/pfx");
    let bonk = Place { store: Store::Steam, app: Some(7), folder: stand.at("games/Bonk"), windows: Some(windows) };
    (stand.installer.computer.places, stand.installer.computer.is_linux) = (vec![bonk], true);
    stand.installer.loaders["loader"].poses_as = Some("winhttp".into());
    stand.installer.pack.games.iter_mut().find(|game| game.id == "bonk").unwrap().steam = Some(7);
    stand
}

fn need(stand: &Stand, id: &str) -> Option<Need> {
    let status = stand.installer.status().unwrap().into_iter().find(|status| status.id == id);
    status.and_then(|status| status.need)
}

#[test]
fn lets_the_loader_into_proton() {
    const FILE: &str = "home/steamapps/compatdata/7/pfx/user.reg";
    let stand = on_linux();
    assert_eq!(need(&stand, "bonk"), Some(Need::Start));
    assert!(matches!(stand.install("bonk", NO), Err(Trouble::Needs { need: Need::Start })));

    stand.put(FILE, REGISTRY.as_bytes());
    let before = stand.snapshot();
    stand.install("bonk", NO).unwrap();
    assert_eq!(stand.state("bonk"), State::Ready);
    let text = fs::read_to_string(stand.at(FILE)).unwrap();
    assert_eq!(text, REGISTRY.replace("52490\n#time", &format!("52490\n{RULE}#time")));

    // Wine puts everything in its own order when the game runs.
    let sorted = |rule: &str| REGISTRY.replace("\"\n\n[", &format!("\"\n{rule}\n[")).replace("52490\n#", "99999\n#");
    stand.put(FILE, sorted(RULE).as_bytes());
    assert_eq!(stand.state("bonk"), State::Ready);
    stand.installer.remove("bonk", false).unwrap();
    assert_eq!(fs::read_to_string(stand.at(FILE)).unwrap(), sorted(""));
    stand.put(FILE, REGISTRY.as_bytes());
    assert_eq!(stand.snapshot(), before);

    // Somebody who deletes the game's Windows gets a new one, which knows nothing of the loader.
    stand.install("bonk", NO).unwrap();
    stand.put(FILE, REGISTRY.as_bytes());
    let status = stand.installer.status_of(stand.game("bonk")).unwrap();
    assert_eq!((status.state, status.loaders[0].state), (State::Broken, LoaderState::Unplugged));
}

#[test]
fn leaves_the_rule_of_the_player_in_proton() {
    let stand = on_linux();
    let registry = REGISTRY.replace("52490\n#time", &format!("52490\n{RULE}#time"));
    stand.put("home/steamapps/compatdata/7/pfx/user.reg", registry.as_bytes());
    let before = stand.snapshot();
    stand.install("bonk", NO).unwrap();
    stand.installer.remove("bonk", false).unwrap();
    assert_eq!(stand.snapshot(), before);
}

#[test]
fn says_what_a_game_on_linux_needs() {
    let mut stand = on_linux();
    stand.put("games/Heroes/Heroes.exe", b"game");
    stand.installer.computer.places.push(place(Store::Named, stand.at("games/Heroes")));
    assert_eq!(need(&stand, "heroes"), None);
    let heroes = stand.installer.pack.games.iter_mut().find(|game| game.id == "heroes").unwrap();
    heroes.only_windows = true;
    assert_eq!(need(&stand, "heroes"), Some(Need::Windows));
    // Whoever does not have it does not hear of it.
    stand.installer.computer.places.pop();
    assert!(stand.installer.status().unwrap().iter().all(|status| status.id != "heroes"));

    // Steam brought the version for Linux.
    fs::rename(stand.at("games/Bonk/Bonk.exe"), stand.at("games/Bonk/Bonk.x86_64")).unwrap();
    assert_eq!(need(&stand, "bonk"), Some(Need::Proton));
    fs::rename(stand.at("games/Bonk/Bonk.x86_64"), stand.at("games/Bonk/Bonk.exe")).unwrap();

    // Nobody knows where a game from elsewhere has its Windows.
    stand.installer.computer.places[0].windows = None;
    assert_eq!(need(&stand, "bonk"), Some(Need::Steam));
    stand.installer.computer.steam_runs = vec![7];
    assert!(matches!(stand.install("bonk", NO), Err(Trouble::Running)));
}

/// The real descriptions of the games in this repository.
#[test]
fn descriptions_are_sound() {
    let loaders = loaders();
    for (id, loader) in &loaders {
        for file in &loader.files {
            assert!(file.url.starts_with("https://") && file.size > 0, "{id}");
            assert!(
                file.sha256.len() == 64 && file.sha256.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)),
                "{id}"
            );
        }
        assert!(loader.page.starts_with("https://"), "{id}");
    }
    let games = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../games");
    let files =
        fs::read_dir(games).unwrap().map(|entry| entry.unwrap().path().join("install.json")).filter(|file| file.is_file());
    let mut count = 0;
    for (file, is_linux) in files.flat_map(|file| [(file.clone(), false), (file, true)]) {
        let game = describe(&fs::read(&file).unwrap(), is_linux).unwrap_or_else(|error| panic!("{}: {error}", file.display()));
        assert!(game.loaders.iter().all(|loader| loaders.contains_key(loader)), "{}", file.display());
        assert!(!game.has.is_empty() && !game.open.en.is_empty() && !game.open.ru.is_empty(), "{}", file.display());
        for pattern in game.made.iter().chain(&game.leaves) {
            let name = pattern.rsplit('/').next().unwrap().to_lowercase();
            assert!(name.contains("sona"), "{pattern} in {} would delete files of others", file.display());
        }
        if let Some(apart) = &game.apart {
            assert!(game.loaders.iter().any(|loader| loaders[loader].proof == apart.versions), "{}", file.display());
            let version = apart.versions.rsplit('-').next().unwrap();
            let family = |to: &String| version.starts_with(to.rsplit('-').next().unwrap());
            assert!(apart.to.values().all(|to| to.contains("{version}") || family(to)), "{}", file.display());
        }
        for line in [&game.line].into_iter().flatten() {
            assert!(line.first_in.is_some() != line.below.is_some(), "{}", file.display());
        }
        count += 1;
    }
    assert!(count >= 38);
}
