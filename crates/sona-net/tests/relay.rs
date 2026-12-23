//! Runs a real relay on a free port and plays with real clients.

use std::fs;
use std::net::SocketAddr;
use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use sona::Trigger;
use sona::protocol::{FromPlayer, MAX_PACKAGE_BYTES, Outfit};
use sona_net::{Client, Event, Status, server};
use tempfile::TempDir;
use tokio::net::TcpListener;
use tokio::runtime::Runtime;

struct Relay {
    address: SocketAddr,
    folder: TempDir,
    /// Dropping it cuts every connection, like a crash.
    _runtime: Runtime,
}

impl Relay {
    fn start(address: &str, budget: u64) -> Self {
        let runtime = Runtime::new().unwrap();
        let folder = TempDir::new().unwrap();
        let listener = runtime.block_on(TcpListener::bind(address)).unwrap();
        let address = listener.local_addr().unwrap();
        runtime.spawn(server::serve(listener, folder.path().to_owned(), budget));
        Self { address, folder, _runtime: runtime }
    }

    fn join(&self, player: &str, watched: &[&str]) -> Client {
        let client = Client::join(&format!("http://{}", self.address), player);
        client.watch(watched.iter().map(|player| player.to_string()).collect());
        client
    }
}

fn relay() -> Relay {
    Relay::start("127.0.0.1:0", u64::MAX)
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

fn package(content: &[u8]) -> (String, Arc<[u8]>) {
    (blake3::hash(content).to_string(), content.into())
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
fn watching_starts_and_ends_at_any_time() {
    let relay = relay();
    let ann = relay.join("ann", &[]);
    ann.wear(outfit(None, 1.0), None);
    let witness = relay.join("witness", &["ann"]);
    expect(&witness, wears("ann", outfit(None, 1.0)));

    // Bob watches late, then turns to someone who is not there yet.
    let bob = relay.join("bob", &["ann"]);
    expect(&bob, wears("ann", outfit(None, 1.0)));
    bob.watch(vec!["cid".into()]);
    expect(&bob, left("ann"));
    let cid = relay.join("cid", &[]);
    cid.wear(outfit(None, 3.0), None);
    expect(&bob, wears("cid", outfit(None, 3.0)));

    // The relay passes on Ann's reaction before Cid's, so Bob would get it first.
    ann.react(Trigger::Damaged, 0.5);
    expect(&witness, reacts("ann"));
    cid.react(Trigger::Damaged, 0.5);
    assert_eq!(expect(&bob, reacts("cid")), []);
}

#[test]
fn a_package_uploads_once_and_arrives_intact() {
    let relay = relay();
    let (ann, bob) = (relay.join("ann", &[]), relay.join("bob", &["ann"]));
    let (hash, bytes) = package(&[7; 100_000]);
    // More often than an address may upload.
    for scale in 0..25 {
        ann.wear(outfit(Some(&hash), scale as f32), Some(bytes.clone()));
        expect(&bob, wears("ann", outfit(Some(&hash), scale as f32)));
    }
    bob.fetch(&hash);
    expect(&bob, Event::Package { hash, bytes: bytes.to_vec() });

    for i in 0..19 {
        let (hash, bytes) = package(&[i]);
        ann.wear(outfit(Some(&hash), 1.0), Some(bytes));
        expect(&bob, wears("ann", outfit(Some(&hash), 1.0)));
    }
    let (hash, bytes) = package(b"one too many");
    ann.wear(outfit(Some(&hash), 1.0), Some(bytes));
    assert!(failure(&ann).contains("429"));
}

#[test]
fn bad_packages_are_rejected() {
    let relay = relay();
    let ann = relay.join("ann", &[]);
    let (hash, _) = package(b"right");
    let (_, wrong) = package(b"wrong");
    ann.wear(outfit(Some(&hash), 1.0), Some(wrong));
    assert!(failure(&ann).contains("422"));
    let (large, bytes) = package(&vec![0; MAX_PACKAGE_BYTES + 1]);
    ann.wear(outfit(Some(&large), 1.0), Some(bytes.clone()));
    assert!(failure(&ann).contains("413"));
    assert_eq!(fs::read_dir(relay.folder.path()).unwrap().count(), 0);

    // Nor does the client believe a relay that stores them anyway.
    fs::write(relay.folder.path().join(format!("{hash}.sona")), b"wrong").unwrap();
    fs::write(relay.folder.path().join(format!("{large}.sona")), &bytes).unwrap();
    ann.fetch(&hash);
    assert!(failure(&ann).contains("different package"));
    ann.fetch(&large);
    assert!(failure(&ann).contains("limit"));
    ann.fetch("../secret");
    assert!(failure(&ann).contains("not the hash"));
}

#[test]
fn the_least_recently_used_package_makes_room() {
    let relay = Relay::start("127.0.0.1:0", 2500);
    let (ann, bob) = (relay.join("ann", &[]), relay.join("bob", &["ann"]));
    let packages = [1, 2, 3].map(|content| package(&[content; 1000]));
    let wear = |(hash, bytes): &(String, Arc<[u8]>)| {
        ann.wear(outfit(Some(hash), 1.0), Some(bytes.clone()));
        expect(&bob, wears("ann", outfit(Some(hash), 1.0)));
    };
    wear(&packages[0]);
    wear(&packages[1]);
    wear(&packages[0]);
    wear(&packages[2]);
    let kept = packages.map(|(hash, _)| relay.folder.path().join(format!("{hash}.sona")).exists());
    assert_eq!(kept, [true, false, true]);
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
fn a_silent_connection_loses_its_player_id() {
    let relay = relay();
    let (mut silent, _) = tungstenite::connect(format!("ws://{}/play", relay.address)).unwrap();
    let join = serde_json::to_string(&FromPlayer::Join { player: "ann".into() }).unwrap();
    silent.send(join.into()).unwrap();
    assert!(silent.read().unwrap().is_ping());
    let ann = relay.join("ann", &[]);
    let before = expect(&ann, Event::Status(Status::Online));
    assert!(before.contains(&Event::Status(Status::Offline)));
}

#[test]
fn clients_recover_when_the_relay_restarts() {
    let relay = relay();
    let (ann, bob) = (relay.join("ann", &[]), relay.join("bob", &["ann"]));
    let (hash, bytes) = package(b"avatar");
    ann.wear(outfit(Some(&hash), 1.0), Some(bytes.clone()));
    expect(&bob, wears("ann", outfit(Some(&hash), 1.0)));

    let address = relay.address.to_string();
    drop(relay);
    expect(&bob, left("ann"));
    expect(&bob, Event::Status(Status::Offline));
    // The new one has an empty folder, so the package has to come again too.
    let _relay = Relay::start(&address, u64::MAX);
    expect(&bob, wears("ann", outfit(Some(&hash), 1.0)));
    bob.fetch(&hash);
    expect(&bob, Event::Package { hash, bytes: bytes.to_vec() });
}
