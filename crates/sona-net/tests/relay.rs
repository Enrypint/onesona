//! Runs a real relay on a free port and plays with real clients.

use std::fs::{self, File};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime};

use serde_json::{Value, json};
use sona::protocol::{FromPlayer, MAX_PACKAGE_BYTES, Outfit};
use sona::{Package, Trigger};
use sona_net::server::{Settings, serve};
use sona_net::{Client, Event, Status};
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
            budget,
            contact: "someone@example.com".into(),
            program: PROGRAM.into(),
            tidy_every: Duration::from_millis(100),
        };
        runtime.spawn(serve(listener, settings));
        Self { address, folder, _runtime: runtime }
    }

    fn join(&self, player: &str, watched: &[&str]) -> Client {
        let client = Client::join(&self.url(""), player, None);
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

    fn file(&self, hash: &str) -> PathBuf {
        self.folder.path().join(format!("packages/{hash}.sona"))
    }

    fn run(&self, arguments: &[&str]) {
        assert!(Command::new(PROGRAM).arg("--folder").arg(self.folder.path()).args(arguments).status().unwrap().success());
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

/// Waits for exactly this event and returns everything that came before.
fn expect(client: &Client, event: Event) -> Vec<Event> {
    wait(client, |other| *other == event).1
}

/// Waits until a package fails and returns the reason.
fn failure(client: &Client) -> String {
    match wait(client, |event| matches!(event, Event::Failed { .. })).0 {
        Event::Failed { reason, .. } => reason,
        _ => unreachable!(),
    }
}

fn outfit(package: Option<&str>, scale: f32) -> Outfit {
    Outfit { package: package.map(str::to_owned), toggles: vec![true, false], scale }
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
fn only_avatars_are_stored() {
    let relay = relay();
    let ann = relay.join("ann", &[]);
    let (hash, _) = package("robin");
    let refuse = |content: &[u8], status: u16, reason: &str| {
        let (answer, text) = relay.put(&blake3::hash(content).to_string(), content);
        assert!(answer == status && text.contains(reason), "{answer} {text}");
    };
    refuse(b"MZ", 422, "Zip");
    refuse(&avatar("endless", &json!([{ "mesh": 0, "children": [0] }])).1, 422, "cannot be used");
    refuse(&vec![0; MAX_PACKAGE_BYTES + 1], 413, "at most 32 MB");
    refuse(&archive("models/sona/00ff/body.mdl", "lua/autorun/evil.lua"), 422, "Garry's Mod");
    refuse(&archive("models/sona/00ff/body.mdl", "models/sona/11ff/body.mdl"), 422, "Garry's Mod");
    assert_eq!(relay.put(&hash, b"something else").0, 422);
    assert_eq!(relay.number("packages"), 0);

    let good = archive("models/sona/00ff/body.mdl", "data_static/sona/00ff.json");
    assert_eq!(relay.put(&blake3::hash(&good).to_string(), &good).0, 201);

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
    assert!(std::iter::from_fn(|| ann.poll()).all(|event| matches!(event, Event::Status(_))));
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
    let before = expect(&second, Event::Status(Status::Offline));
    assert_eq!(before, [Event::Status(Status::Connecting)]);
    drop(first);
    expect(&second, Event::Status(Status::Online));
}

#[test]
fn a_player_id_belongs_to_whoever_claimed_it() {
    let relay = relay();
    let game = sona_net::pseudonym("minecraft", "ann");
    let home = TempDir::new().unwrap();
    let secret = sona_net::secret(home.path());
    assert_eq!(secret, sona_net::secret(home.path()));
    let join = |secret| Client::join(&relay.url(""), &game, secret);
    let is_refused = |client: Client| {
        let before = expect(&client, Event::Status(Status::Offline));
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
    assert_eq!(expect(&bob, wears(&game, outfit(None, 2.0))), [left(&game)]);
    drop((ann, again));
    expect(&bob, left(&game));
    is_refused(join(None));

    relay.run(&["release", "minecraft", "ann"]);
    expect(&join(None), Event::Status(Status::Online));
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
fn clients_recover_when_the_relay_restarts() {
    let relay = relay();
    let (ann, bob) = (relay.join("ann", &["bob"]), relay.join("bob", &["ann"]));
    let (hash, bytes) = package("robin");
    ann.wear(outfit(Some(&hash), 1.0), Some(bytes.clone()));
    expect(&bob, wears("ann", outfit(Some(&hash), 1.0)));

    let (address, folder) = (relay.address.to_string(), relay.folder.clone());
    drop(relay);
    expect(&bob, left("ann"));
    expect(&bob, Event::Status(Status::Offline));
    // Nothing but the status says that the relay is away.
    bob.fetch(&hash);
    let _relay = Relay::start(&address, folder, u64::MAX);
    let (mut package, mut outfits) = (None, Vec::new());
    while package.is_none() || outfits.is_empty() {
        match wait(&bob, |event| !matches!(event, Event::Status(_))).0 {
            Event::Package { bytes, .. } => package = Some(bytes),
            Event::Wears { outfit, .. } => outfits.push(outfit),
            event => panic!("{event:?}"),
        }
    }
    assert_eq!((package.unwrap(), outfits), (bytes.to_vec(), vec![outfit(Some(&hash), 1.0)]));
}
