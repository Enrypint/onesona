//! Runs a real relay on a free port and plays with real clients.

use std::fs::{self, File};
use std::io::Write;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime};

use lzma_rust2::{LzmaOptions, LzmaWriter};
use serde_json::{Value, json};
use sona::protocol::{FromPlayer, MAX_PACKAGE_BYTES, Outfit};
use sona::{Package, Trigger};
use sona_net::claims::Claims;
use sona_net::server::{Settings, serve};
use sona_net::storage::Storage;
use sona_net::{Client, Event, Status, pseudonym, upload, withdraw};
use tempfile::TempDir;
use tokio::net::TcpListener;
use tokio::runtime::Runtime;

const PROGRAM: &str = env!("CARGO_BIN_EXE_sona-relay");

struct Relay {
    address: SocketAddr,
    folder: Arc<TempDir>,
    /// Dropping it cuts every connection, like a crash.
    _runtime: Runtime,
}

impl Relay {
    fn start(address: &str, folder: Arc<TempDir>, budget: u64) -> Self {
        let runtime = Runtime::new().unwrap();
        let listener = runtime.block_on(TcpListener::bind(address)).unwrap();
        let address = listener.local_addr().unwrap();
        let settings = Settings {
            folder: folder.path().to_owned(),
            secret: folder.path().join("secret"),
            budget,
            contact: "someone@example.com".into(),
            program: PROGRAM.into(),
            checks: 1,
            tidy_every: Duration::from_millis(100),
        };
        runtime.spawn(serve(listener, settings));
        let relay = Self { address, folder, _runtime: runtime };
        // It answers once its folders are there.
        relay.number("players");
        relay
    }

    fn join(&self, player: &str, watched: &[&str]) -> Client {
        self.join_with(player, watched, None, "")
    }

    fn join_with(&self, player: &str, watched: &[&str], secret: Option<&str>, code: &str) -> Client {
        let client = Client::join(&self.url(""), player, secret.map(str::to_owned), code);
        client.watch(watched.iter().map(|player| player.to_string()).collect());
        client
    }

    fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.address)
    }

    /// Uploads without the manners of the client. Returns the status and the reason.
    fn put(&self, hash: &str, bytes: &[u8]) -> (u16, String) {
        let request = ureq::put(self.url(&format!("/packages/{hash}"))).config().http_status_as_error(false).build();
        let mut answer = request.header("Expect", "100-continue").send(bytes).unwrap();
        (answer.status().as_u16(), answer.body_mut().read_to_string().unwrap())
    }

    /// One of the numbers in `/health`.
    fn number(&self, name: &str) -> u64 {
        let numbers = ureq::get(self.url("/health")).call().unwrap().body_mut().read_to_string().unwrap();
        numbers.lines().find_map(|line| line.strip_prefix(name)?.trim().parse().ok()).unwrap()
    }

    /// How many packages the relay keeps.
    fn packages(&self) -> usize {
        fs::read_dir(self.folder.path().join("packages")).unwrap().count()
    }

    fn file(&self, hash: &str) -> PathBuf {
        self.folder.path().join(format!("packages/{hash}.sona"))
    }

    fn run(&self, arguments: &[&str]) {
        let secret = self.folder.path().join("secret");
        let mut command = Command::new(PROGRAM);
        command.arg("--folder").arg(self.folder.path()).arg("--secret").arg(secret).args(arguments);
        assert!(command.status().unwrap().success());
    }
}

fn relay() -> Relay {
    Relay::start("127.0.0.1:0", Arc::new(TempDir::new().unwrap()), u64::MAX)
}

/// Waits for an event that `matches` and returns it with everything that came before.
fn wait(client: &Client, matches: impl Fn(&Event) -> bool) -> (Event, Vec<Event>) {
    let start = Instant::now();
    let mut before = Vec::new();
    while start.elapsed() < Duration::from_secs(20) {
        match client.poll() {
            Some(event) if matches(&event) => return (event, before),
            Some(event) => before.push(event),
            None => sleep(Duration::from_millis(1)),
        }
    }
    panic!("only got {before:?}");
}

/// Waits for exactly this event and returns everything that came before, except greetings.
fn expect(client: &Client, event: Event) -> Vec<Event> {
    let mut before = wait(client, |other| *other == event).1;
    before.retain(|event| !is_greeting(event));
    before
}

/// Whether a player only says that they are here.
fn is_greeting(event: &Event) -> bool {
    matches!(event, Event::Wears { outfit, .. } if *outfit == Outfit::default())
}

/// Waits until a package fails and returns the reason.
fn failure(client: &Client) -> String {
    match wait(client, |event| matches!(event, Event::Failed { .. })).0 {
        Event::Failed { reason, .. } => reason,
        _ => unreachable!(),
    }
}

fn outfit(package: Option<&str>, scale: f32) -> Outfit {
    Outfit { package: package.map(str::to_owned), toggles: vec![true, false], scale, states: vec![Trigger::Sleeping] }
}

fn wears(player: &str, outfit: Outfit) -> Event {
    Event::Wears { player: player.into(), outfit }
}

fn reacts(player: &str) -> Event {
    Event::Reacts { player: player.into(), trigger: Trigger::Damaged, value: 0.5 }
}

fn left(player: &str) -> Event {
    Event::Left { player: player.into() }
}

/// Hash and content of a small avatar.
fn package(name: &str) -> (String, Arc<[u8]>) {
    avatar(name, &json!([{ "mesh": 0 }]))
}

/// A triangle for every node that has the mesh.
fn avatar(name: &str, nodes: &Value) -> (String, Arc<[u8]>) {
    let model = json!({
        "asset": { "version": "2.0" },
        "scenes": [{ "nodes": [0] }],
        "nodes": nodes,
        "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0 } }] }],
        "accessors": [{ "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3" }],
        "bufferViews": [{ "buffer": 0, "byteLength": 36 }],
        "buffers": [{ "byteLength": 36 }],
    });
    let mut text = model.to_string().into_bytes();
    text.resize(text.len().next_multiple_of(4), b' ');
    let corners = [[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]].concat();
    let corners: Vec<u8> = corners.iter().flat_map(|number| number.to_le_bytes()).collect();
    let mut file = b"glTF\x02\0\0\0".to_vec();
    file.extend((28 + text.len() as u32 + corners.len() as u32).to_le_bytes());
    for (kind, chunk) in [(b"JSON", &text), (b"BIN\0", &corners)] {
        file.extend((chunk.len() as u32).to_le_bytes());
        file.extend(kind);
        file.extend(chunk);
    }
    let manifest = json!({ "id": name, "name": name, "model": "model.glb" });
    let files = [("sona.json".into(), manifest.to_string().into_bytes()), ("model.glb".into(), file)];
    let bytes = Package { files: files.into() }.zip().unwrap();
    (blake3::hash(&bytes).to_string(), bytes.into())
}

#[test]
fn players_see_each_other() {
    let relay = relay();
    let (ann, bob) = (relay.join("ann", &["bob"]), relay.join("bob", &["ann"]));
    ann.wear(outfit(None, 1.0), None);
    bob.wear(outfit(None, 2.0), None);
    expect(&ann, wears("bob", outfit(None, 2.0)));
    expect(&bob, wears("ann", outfit(None, 1.0)));
    bob.react(Trigger::Damaged, 0.5);
    expect(&ann, reacts("bob"));
    drop(bob);
    expect(&ann, left("bob"));
}

#[test]
fn only_players_who_name_each_other_meet() {
    let relay = relay();
    let ann = relay.join("ann", &["friend"]);
    ann.wear(outfit(None, 1.0), None);
    let friend = relay.join("friend", &["ann"]);
    expect(&friend, wears("ann", outfit(None, 1.0)));

    // Bob names Ann, who does not know him, and somebody who is not there.
    let bob = relay.join("bob", &["ann", "cid"]);
    bob.wear(outfit(None, 2.0), None);
    let cid = relay.join("cid", &["bob"]);
    cid.wear(outfit(None, 3.0), None);
    let online = [Event::Status(Status::Connecting), Event::Status(Status::Online)];
    assert_eq!(expect(&bob, wears("cid", outfit(None, 3.0))), online);
    expect(&cid, wears("bob", outfit(None, 2.0)));
    ann.react(Trigger::Damaged, 0.5);
    expect(&friend, reacts("ann"));

    // Now she sees him too, so both hear about the other, and until one of them looks away.
    ann.watch(vec!["friend".into(), "bob".into()]);
    expect(&ann, wears("bob", outfit(None, 2.0)));
    assert_eq!(expect(&bob, wears("ann", outfit(None, 1.0))), []);
    ann.watch(vec!["friend".into()]);
    expect(&ann, left("bob"));
    assert_eq!(expect(&bob, left("ann")), []);

    // The relay would pass on Ann's reaction before Cid's.
    ann.react(Trigger::Damaged, 0.5);
    expect(&friend, reacts("ann"));
    cid.react(Trigger::Damaged, 0.5);
    assert_eq!(expect(&bob, reacts("cid")), []);
}

#[test]
fn a_package_uploads_once_and_arrives_intact() {
    let relay = relay();
    let (ann, bob) = (relay.join("ann", &["bob"]), relay.join("bob", &["ann"]));
    let (hash, bytes) = package("robin");
    for scale in [1.0, 2.0, 3.0] {
        ann.wear(outfit(Some(&hash), scale), Some(bytes.clone()));
        expect(&bob, wears("ann", outfit(Some(&hash), scale)));
    }
    assert_eq!(relay.number("uploads"), 1);
    bob.fetch(&hash);
    expect(&bob, Event::Package { hash, bytes: bytes.to_vec() });
}

#[test]
fn a_download_goes_on_where_it_broke_off() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let bytes: Vec<u8> = (0..100_000u32).flat_map(u32::to_le_bytes).collect();
    let package = bytes.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut request = [0; 1000];
            let length = std::io::Read::read(&mut stream, &mut request).unwrap();
            let request = String::from_utf8_lossy(&request[..length]).to_lowercase();
            if !request.starts_with("get /packages") {
                continue;
            }
            let begin = request.split_once("bytes=").map_or(0, |(_, rest)| rest.split_once('-').unwrap().0.parse().unwrap());
            let (status, rest) = (if begin > 0 { "206 Partial Content" } else { "200 OK" }, &package[begin..]);
            write!(stream, "HTTP/1.1 {status}\r\nContent-Length: {}\r\n\r\n", rest.len()).unwrap();
            // The connection ends after half of it at most, so starting over would never end.
            stream.write_all(&rest[..rest.len().min(200_000)]).unwrap();
        }
    });
    let client = Client::join(&url, "ann", None, "");
    let hash = blake3::hash(&bytes).to_string();
    client.fetch(&hash);
    assert_eq!(wait(&client, |event| !matches!(event, Event::Status(_))).0, Event::Package { hash, bytes });
}

#[test]
fn an_avatar_stays_home_until_somebody_comes() {
    let relay = relay();
    let ann = relay.join("ann", &["bob"]);
    let (hash, bytes) = package("robin");
    ann.wear(outfit(Some(&hash), 1.0), Some(bytes));
    expect(&ann, Event::Status(Status::Online));
    sleep(Duration::from_millis(300));
    assert_eq!((relay.number("players"), relay.number("uploads")), (1, 0));
    let bob = relay.join("bob", &["ann"]);
    expect(&bob, wears("ann", outfit(Some(&hash), 1.0)));
    assert_eq!(relay.number("uploads"), 1);
}

#[test]
fn a_code_keeps_friends_among_themselves() {
    let relay = relay();
    let with_code = |player, others: [&str; 2]| relay.join_with(player, &others, None, "K7QM2XVD9TRA");
    let (ann, bob) = (with_code("ann", ["bob", "cid"]), with_code("bob", ["ann", "cid"]));
    let cid = relay.join("cid", &["ann", "bob"]);
    ann.wear(outfit(None, 1.0), None);
    cid.wear(outfit(None, 3.0), None);
    expect(&bob, wears("ann", outfit(None, 1.0)));
    ann.react(Trigger::Damaged, 0.5);
    assert_eq!(expect(&bob, reacts("ann")), []);
    drop(ann);
    expect(&bob, left("ann"));
    assert!(std::iter::from_fn(|| cid.poll()).all(|event| matches!(event, Event::Status(_))));
}

#[test]
fn who_stored_an_avatar_can_delete_it() {
    let relay = relay();
    let ann = relay.join_with("ann", &["bob"], Some("ann's secret"), "");
    let bob = relay.join("bob", &["ann"]);
    let (hash, bytes) = package("robin");
    ann.wear(outfit(Some(&hash), 1.0), Some(bytes.clone()));
    expect(&bob, wears("ann", outfit(Some(&hash), 1.0)));
    // It stays while somebody wears it.
    let deed = pseudonym(&format!("package {}", pseudonym("ann's secret", &relay.url(""))), &hash);
    let request = ureq::delete(relay.url(&format!("/packages/{hash}"))).header("Authorization", format!("Bearer {deed}"));
    assert_eq!(request.config().http_status_as_error(false).build().call().unwrap().status(), 409);
    drop(ann);
    expect(&bob, left("ann"));
    assert!(withdraw(&relay.url(""), &hash, "bob's secret").unwrap_err().contains("somebody else"));
    assert!(relay.file(&hash).exists());
    withdraw(&relay.url(""), &hash, "ann's secret").unwrap();
    assert!(!relay.file(&hash).exists());
    withdraw(&relay.url(""), &hash, "ann's secret").expect("what is gone already is no problem");
    // The games that convert avatars store them without a connection.
    assert_eq!(upload(&relay.url(""), &bytes, Some("bob's secret")).as_ref(), Ok(&hash));
    withdraw(&relay.url("/"), &hash, "bob's secret").unwrap();
    assert_eq!(relay.packages(), 0);
}

#[test]
fn unused_avatars_go_after_a_week() {
    let folder = TempDir::new().unwrap();
    let storage = Storage::open(folder.path(), u64::MAX).unwrap();
    let days = |days: u64| SystemTime::now() - Duration::from_secs(days * 24 * 3600);
    let [old, new] = ["old", "new"].map(|name| blake3::hash(name.as_bytes()).to_string());
    for (hash, age) in [(&old, 8), (&new, 6)] {
        for file in [format!("packages/{hash}.sona"), format!("owners/{hash}")] {
            File::create(folder.path().join(file)).unwrap().set_modified(days(age)).unwrap();
        }
    }
    storage.tidy().unwrap();
    let left = |place: &str| fs::read_dir(folder.path().join(place)).unwrap().count();
    assert_eq!((left("packages"), left("owners")), (1, 1));
    assert!(storage.find(&old).is_none() && storage.find(&new).is_some());
}

#[test]
fn only_avatars_are_stored() {
    let relay = relay();
    let (ann, _bob) = (relay.join("ann", &["bob"]), relay.join("bob", &["ann"]));
    let (hash, _) = package("robin");
    let refuse = |content: &[u8], status: u16, reason: &str| {
        let (answer, text) = relay.put(&blake3::hash(content).to_string(), content);
        assert!(answer == status && text.contains(reason), "{answer} {text}");
    };
    refuse(b"MZ", 422, "Zip");
    refuse(&avatar("endless", &json!([{ "mesh": 0, "children": [0] }])).1, 422, "cannot be used");
    refuse(&vec![0; MAX_PACKAGE_BYTES + 1], 413, "at most 32 MB");
    assert_eq!(relay.put(&hash, b"something else").0, 422);
    assert_eq!(relay.packages(), 0);

    // Nor does the client believe a relay that stores something else.
    fs::write(relay.file(&hash), b"something else").unwrap();
    ann.fetch(&hash);
    assert!(failure(&ann).contains("different package"));
    ann.fetch("../secret");
    assert!(failure(&ann).contains("not the hash"));
    // What the relay will never take is reported, everything else is tried again.
    ann.wear(outfit(Some(&blake3::hash(b"MZ").to_string()), 1.0), Some(b"MZ".as_slice().into()));
    assert!(failure(&ann).contains("cannot be used"));
}

#[test]
fn avatars_for_garrys_mod_come_packed() {
    let relay = relay();
    let put = |content: &[u8]| relay.put(&blake3::hash(content).to_string(), content);
    let archive = |second| archive("models/sona/00ff/body.mdl", second);
    let good = archive("data_static/sona/00ff.json");
    assert_eq!(put(&pack(&good)).0, 201);

    let mut boastful = pack(&good);
    boastful[5] += 1;
    let cut = &pack(&good)[..40];
    let [script, stranger] = ["lua/autorun/evil.lua", "models/sona/11ff/body.mdl"].map(|path| pack(&archive(path)));
    for bad in [&script, &stranger, &boastful, cut, &pack(&vec![0; MAX_PACKAGE_BYTES + 1])] {
        let (status, text) = put(bad);
        assert!(status == 422 && text.contains("Garry's Mod"), "{status} {text}");
    }
    assert_eq!(put(&good).0, 422);
    assert_eq!(relay.packages(), 1);
}

fn pack(bytes: &[u8]) -> Vec<u8> {
    let mut writer = LzmaWriter::new_use_header(Vec::new(), &LzmaOptions::with_preset(1), Some(bytes.len() as u64)).unwrap();
    writer.write_all(bytes).unwrap();
    writer.finish().unwrap()
}

/// An archive as Garry's Mod mounts it, with two files of one byte each.
fn archive(first: &str, second: &str) -> Vec<u8> {
    let mut archive = b"GMAD\x03".to_vec();
    archive.extend([0; 17]);
    archive.extend(b"Robin\0{}\0Sona\0\x01\0\0\0");
    for (number, path) in [(1u32, first), (2, second)] {
        archive.extend(number.to_le_bytes());
        archive.extend(path.bytes());
        archive.extend([0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    }
    archive.extend([0; 4 + 2 + 4]);
    archive
}

#[test]
fn an_address_has_its_share() {
    let relay = relay();
    let (hash, bytes) = package("robin");
    let answers: Vec<u16> = (0..11).map(|_| relay.put(&hash, b"junk").0).collect();
    assert!(answers[..10].iter().all(|status| *status == 422) && answers[10] == 429, "{answers:?}");

    // The client waits without a word, and what is stored already can still be worn.
    let (ann, bob) = (relay.join("ann", &["bob"]), relay.join("bob", &["ann"]));
    ann.wear(outfit(Some(&hash), 1.0), Some(bytes));
    let (stored, bytes) = package("wren");
    fs::write(relay.file(&stored), &bytes).unwrap();
    while relay.number("refused") < 2 {
        sleep(Duration::from_millis(5));
    }
    ann.wear(outfit(Some(&stored), 1.0), Some(bytes));
    expect(&bob, wears("ann", outfit(Some(&stored), 1.0)));
    assert!(std::iter::from_fn(|| ann.poll()).all(|event| matches!(event, Event::Status(_)) || is_greeting(&event)));
}

#[test]
fn a_bad_line_is_no_offence() {
    let relay = relay();
    let (hash, bytes) = package("robin");
    for _ in 0..20 {
        let mut stream = std::net::TcpStream::connect(relay.address).unwrap();
        write!(stream, "PUT /packages/{hash} HTTP/1.1\r\nHost: relay\r\nContent-Length: {}\r\n\r\n", bytes.len()).unwrap();
        stream.write_all(&bytes[..100]).unwrap();
    }
    while relay.packages() > 0 {
        sleep(Duration::from_millis(5));
    }
    assert_eq!(relay.put(&hash, &bytes).0, 201);
}

#[test]
fn packages_that_nobody_wears_make_room() {
    let packages = ["old", "older", "worn", "new", "more"].map(package);
    let size = packages[0].1.len() as u64;
    let relay = Relay::start("127.0.0.1:0", Arc::new(TempDir::new().unwrap()), 3 * size + size / 2);
    let (ann, bob) = (relay.join("ann", &["bob"]), relay.join("bob", &["ann"]));
    for (hash, bytes) in &packages[..3] {
        ann.wear(outfit(Some(hash), 1.0), Some(bytes.clone()));
        expect(&bob, wears("ann", outfit(Some(hash), 1.0)));
    }
    for (package, hours) in packages[..3].iter().zip([1, 2, 3]) {
        let file = File::options().write(true).open(relay.file(&package.0)).unwrap();
        file.set_modified(SystemTime::now() - Duration::from_secs(hours * 3600)).unwrap();
    }
    // Ann still wears the one that nobody has asked for in three hours.
    let is_marked = || relay.file(&packages[2].0).metadata().unwrap().modified().unwrap().elapsed().unwrap().as_secs() < 60;
    while !is_marked() {
        sleep(Duration::from_millis(5));
    }
    assert_eq!(relay.put(&packages[3].0, &packages[3].1).0, 201);
    assert_eq!(packages.each_ref().map(|(hash, _)| relay.file(hash).exists()), [true, false, true, true, false]);
    // The last hour's packages are gone too, and all others are in use.
    assert_eq!(relay.put(&packages[4].0, &packages[4].1).0, 201);
    assert_eq!(relay.put(&packages[1].0, &packages[1].1).0, 507);
}

#[test]
fn a_blocked_avatar_disappears() {
    let relay = relay();
    let (ann, bob) = (relay.join("ann", &["bob"]), relay.join("bob", &["ann"]));
    let (hash, bytes) = package("robin");
    ann.wear(outfit(Some(&hash), 1.0), Some(bytes.clone()));
    expect(&bob, wears("ann", outfit(Some(&hash), 1.0)));
    relay.run(&["block", &hash]);
    expect(&bob, wears("ann", Outfit::default()));
    assert!(failure(&ann).contains("blocked"));
    bob.fetch(&hash);
    assert!(failure(&bob).contains("blocked"));
    ann.wear(outfit(Some(&hash), 2.0), Some(bytes));
    assert!(failure(&ann).contains("blocked"));
}

#[test]
fn a_player_id_belongs_to_one_connection() {
    let relay = relay();
    let first = relay.join("ann", &[]);
    expect(&first, Event::Status(Status::Online));
    let second = relay.join("ann", &[]);
    let before = expect(&second, Event::Status(Status::Taken));
    assert_eq!(before, [Event::Status(Status::Connecting)]);
    drop((first, second));
    while relay.number("players") > 0 {
        sleep(Duration::from_millis(5));
    }
    expect(&relay.join("ann", &[]), Event::Status(Status::Online));
}

#[test]
fn a_player_id_belongs_to_whoever_claimed_it() {
    let relay = relay();
    let game = sona_net::pseudonym("minecraft", "ann");
    let home = TempDir::new().unwrap();
    let secret = sona_net::secret(home.path());
    assert_eq!(secret, sona_net::secret(home.path()));
    let join = |secret| Client::join(&relay.url(""), &game, secret, "");
    let is_refused = |client: Client| {
        let before = expect(&client, Event::Status(Status::Taken));
        assert_eq!(before, [Event::Status(Status::Connecting)]);
    };
    let bob = relay.join("bob", &[&game]);
    let ann = join(secret.clone());
    ann.watch(vec!["bob".into()]);
    ann.wear(outfit(None, 1.0), None);
    expect(&bob, wears(&game, outfit(None, 1.0)));
    is_refused(join(None));
    is_refused(join(Some("a guess".into())));

    // Ann herself can come back at any time, even while her old connection seems alive.
    let again = join(secret);
    expect(&again, Event::Status(Status::Online));
    expect(&ann, Event::Status(Status::Offline));
    again.watch(vec!["bob".into()]);
    again.wear(outfit(None, 2.0), None);
    // Nobody sees her without the avatar in between.
    assert_eq!(expect(&bob, wears(&game, outfit(None, 2.0))), []);
    drop((ann, again));
    expect(&bob, left(&game));
    is_refused(join(None));

    relay.run(&["release", "minecraft", "ann"]);
    expect(&join(None), Event::Status(Status::Online));
}

#[test]
fn files_do_not_tell_whose_they_are() {
    let folder = TempDir::new().unwrap();
    let [secret, another] = ["secret", "another"].map(|name| folder.path().join(name));
    let (ann, owner) = (pseudonym("minecraft", "ann"), pseudonym("", "ann's secret"));
    Claims::open(folder.path(), &secret).unwrap().keep(&ann, &owner).unwrap();

    let file = fs::read_dir(folder.path().join("claims")).unwrap().next().unwrap().unwrap();
    let name = file.file_name().into_string().unwrap();
    assert!(![ann.clone(), blake3::hash(ann.as_bytes()).to_string()].contains(&name), "anybody can compute that");
    let visit = file.metadata().unwrap().modified().unwrap();
    let day = 24 * 3600;
    assert_eq!(visit.duration_since(SystemTime::UNIX_EPOCH).unwrap().as_nanos() % (day * 1_000_000_000), 0);
    assert!(visit.elapsed().unwrap() < Duration::from_secs(day as u64 + 60));

    // The relay itself still knows after a restart, and nobody does without its secret.
    assert_eq!(Claims::open(folder.path(), &secret).unwrap().owner(&ann), Some(owner));
    assert_eq!(Claims::open(folder.path(), &another).unwrap().owner(&ann), None);
    fs::write(&another, "short").unwrap();
    assert!(Claims::open(folder.path(), &another).is_err(), "a damaged secret would make the relay forget everybody");
}

#[test]
fn player_ids_are_free_again_after_a_week() {
    let folder = TempDir::new().unwrap();
    let claims = Claims::open(folder.path(), &folder.path().join("secret")).unwrap();
    let owner = pseudonym("", "a secret");
    for (player, days) in [("old", 8), ("new", 6)] {
        claims.keep(player, &owner).unwrap();
        let file = fs::read_dir(folder.path().join("claims")).unwrap().map(|file| file.unwrap().path());
        let file = file.max_by_key(|file| file.metadata().unwrap().modified().unwrap()).unwrap();
        let visit = SystemTime::now() - Duration::from_secs(days * 24 * 3600);
        File::options().write(true).open(file).unwrap().set_modified(visit).unwrap();
    }
    claims.tidy().unwrap();
    assert_eq!((claims.owner("old"), claims.owner("new")), (None, Some(owner)));
}

#[test]
fn a_silent_connection_loses_its_player_id() {
    let relay = relay();
    let (mut silent, _) = tungstenite::connect(format!("ws://{}/play", relay.address)).unwrap();
    let join = serde_json::to_string(&FromPlayer::Join { player: "ann".into() }).unwrap();
    silent.send(join.into()).unwrap();
    assert!(silent.read().unwrap().is_ping());
    let start = Instant::now();
    while relay.number("players") > 0 {
        assert!(start.elapsed() < Duration::from_secs(20));
        sleep(Duration::from_millis(100));
    }
}

#[test]
fn nobody_loses_an_avatar_when_a_connection_breaks_off() {
    let relay = relay();
    let bob = relay.join("bob", &["ann"]);
    let connect = || {
        let (mut ann, _) = tungstenite::connect(format!("ws://{}/play", relay.address)).unwrap();
        let wear = |outfit| FromPlayer::Wear(outfit);
        let messages = [
            FromPlayer::Join { player: "ann".into() },
            FromPlayer::Watch { players: vec!["bob".into()] },
            wear(Outfit::default()),
            wear(outfit(None, 1.0)),
        ];
        messages.iter().for_each(|message| ann.send(serde_json::to_string(message).unwrap().into()).unwrap());
        ann
    };
    let ann = connect();
    expect(&bob, wears("ann", outfit(None, 1.0)));
    drop(ann);
    while relay.number("players") > 1 {
        sleep(Duration::from_millis(5));
    }
    // She greets again before she says what she wears, and neither that nor her absence reaches the game.
    let mut ann = connect();
    assert_eq!(wait(&bob, |_| true).0, wears("ann", outfit(None, 1.0)));
    // Whoever says goodbye is gone at once.
    ann.close(None).unwrap();
    ann.flush().unwrap();
    assert_eq!(wait(&bob, |_| true).0, left("ann"));
}

#[test]
fn a_player_who_comes_back_into_sight_wears_their_avatar_at_once() {
    let relay = relay();
    let (ann, bob) = (relay.join("ann", &["bob"]), relay.join("bob", &["ann"]));
    ann.wear(outfit(None, 1.0), None);
    expect(&bob, wears("ann", outfit(None, 1.0)));
    bob.watch(vec![]);
    expect(&bob, left("ann"));
    // Even without the relay.
    drop(relay);
    expect(&bob, Event::Status(Status::Offline));
    bob.watch(vec!["ann".into()]);
    expect(&bob, wears("ann", Outfit { states: vec![], ..outfit(None, 1.0) }));
}

#[test]
fn nobody_makes_the_relay_wait_for_a_message_that_is_too_long() {
    let relay = relay();
    let (mut socket, _) = tungstenite::connect(format!("ws://{}/play", relay.address)).unwrap();
    let tungstenite::stream::MaybeTlsStream::Plain(stream) = socket.get_mut() else { unreachable!() };
    // A text of 16 MB begins, and the rest never comes.
    let mut start = vec![0x81, 0xFF];
    start.extend((16u64 << 20).to_be_bytes());
    start.extend([0; 4]);
    stream.write_all(&start).unwrap();
    let begin = Instant::now();
    assert!(socket.read().is_err());
    assert!(begin.elapsed() < Duration::from_secs(5));
}

#[test]
fn clients_recover_when_the_relay_restarts() {
    let relay = relay();
    let (ann, bob) = (relay.join("ann", &["bob"]), relay.join("bob", &["ann"]));
    let (hash, bytes) = package("robin");
    ann.wear(outfit(Some(&hash), 1.0), Some(bytes.clone()));
    expect(&bob, wears("ann", outfit(Some(&hash), 1.0)));

    let (address, folder) = (relay.address.to_string(), relay.folder.clone());
    drop(relay);
    // Nothing but the status says that the relay is away, and Ann keeps her avatar.
    assert_eq!(expect(&bob, Event::Status(Status::Offline)), []);
    bob.fetch(&hash);
    let _relay = Relay::start(&address, folder, u64::MAX);
    let (mut package, mut outfits) = (None, Vec::new());
    while package.is_none() || outfits.is_empty() {
        match wait(&bob, |event| !matches!(event, Event::Status(_)) && !is_greeting(event)).0 {
            Event::Package { bytes, .. } => package = Some(bytes),
            Event::Wears { outfit, .. } => outfits.push(outfit),
            event => panic!("{event:?}"),
        }
    }
    assert_eq!((package.unwrap(), outfits), (bytes.to_vec(), vec![outfit(Some(&hash), 1.0)]));
}
