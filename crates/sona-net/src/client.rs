//! The player's side: a handle that never blocks the game, and the threads that do the waiting.
//!
//! One thread keeps the WebSocket alive, one uploads and one downloads, so a large package never delays a message.

use std::collections::{HashSet, VecDeque};
use std::error::Error;
use std::io::ErrorKind;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use sona::Trigger;
use sona::protocol::{FromPlayer, FromRelay, MAX_PACKAGE_BYTES, Outfit};
use tungstenite::http::Uri;
use tungstenite::protocol::WebSocketConfig;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};
use ureq::Agent;

use crate::pace::Pace;
use crate::{IDLE_TIMEOUT, MAX_MESSAGE_BYTES, MAX_WATCHED, TRANSFER_TIMEOUT, is_hash};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const FIRST_PAUSE: Duration = Duration::from_millis(250);
const LONGEST_PAUSE: Duration = Duration::from_secs(5);
/// How often the socket is checked for messages. Shorter than a frame, so nobody sees the delay.
const TICK: Duration = Duration::from_millis(15);

/// A connection to the relay. Dropping it disconnects and ends the threads, at the latest when the current transfer ends.
pub struct Client {
    commands: Sender<Command>,
    fetches: Sender<String>,
    events: Mutex<Receiver<Event>>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Status(Status),
    Wears {
        player: String,
        outfit: Outfit,
    },
    Reacts {
        player: String,
        trigger: Trigger,
        value: f32,
    },
    /// Nothing is known about the player any more: they left, the connection was lost or the watch list changed.
    Left {
        player: String,
    },
    Package {
        hash: String,
        bytes: Vec<u8>,
    },
    /// The package could not be downloaded, or uploaded if it is the player's own. Nothing tries again by itself.
    Failed {
        hash: String,
        reason: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Offline,
    Connecting,
    Online,
}

type Package = Arc<[u8]>;

enum Command {
    Watch(Vec<String>),
    Wear(Outfit, Option<Package>),
    React(Trigger, f32),
    /// The relay has the package with this hash.
    Stored(String),
    Leave,
}

impl Client {
    /// `relay` is an http(s) address. The client connects in the background and again whenever the connection is lost.
    pub fn join(relay: &str, player: &str) -> Self {
        let (commands, inbox) = channel();
        let (fetches, wanted) = channel();
        let (events, news) = channel();
        let (uploads, packages) = channel();
        let relay = relay.trim_end_matches('/').to_owned();
        let http = agent();
        thread::spawn({
            let (http, relay, events) = (http.clone(), relay.clone(), events.clone());
            move || download_all(&http, &relay, &wanted, &events)
        });
        thread::spawn({
            let (relay, commands, events) = (relay.clone(), commands.clone(), events.clone());
            move || upload_all(&http, &relay, &packages, &commands, &events)
        });
        let join = FromPlayer::Join { player: player.to_owned() };
        let link = Link {
            relay,
            join,
            inbox,
            events,
            uploads,
            online: false,
            watched: Vec::new(),
            worn: None,
            outbox: VecDeque::new(),
            others: HashSet::new(),
        };
        thread::spawn(move || link.run());
        Self { commands, fetches, events: Mutex::new(news) }
    }

    /// Names the players to hear about, instead of those named before. Only the first 256 count.
    pub fn watch(&self, players: Vec<String>) {
        let _ = self.commands.send(Command::Watch(players));
    }

    /// Shows an outfit to whoever watches, now and after every reconnect. They keep seeing the previous one until
    /// the relay has the package.
    pub fn wear(&self, outfit: Outfit, package: Option<Arc<[u8]>>) {
        let _ = self.commands.send(Command::Wear(outfit, package));
    }

    /// Tells whoever watches about something that just happened. While offline it is forgotten.
    pub fn react(&self, trigger: Trigger, value: f32) {
        let _ = self.commands.send(Command::React(trigger, value));
    }

    /// Asks for a package. [`Event::Package`] or [`Event::Failed`] answers.
    pub fn fetch(&self, hash: &str) {
        let _ = self.fetches.send(hash.to_owned());
    }

    pub fn poll(&self) -> Option<Event> {
        self.events.lock().unwrap_or_else(PoisonError::into_inner).try_recv().ok()
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Leave);
    }
}

/// The handle is gone, so the thread ends.
struct Dropped;

/// The thread that keeps the player connected.
struct Link {
    relay: String,
    join: FromPlayer,
    inbox: Receiver<Command>,
    events: Sender<Event>,
    uploads: Sender<(String, Package)>,
    online: bool,
    watched: Vec<String>,
    worn: Option<(Outfit, Option<Package>)>,
    /// What the relay's pace holds back.
    outbox: VecDeque<FromPlayer>,
    /// The watched players whose outfit the game knows.
    others: HashSet<String>,
}

impl Link {
    fn run(mut self) -> Result<(), Dropped> {
        let mut pause = FIRST_PAUSE;
        loop {
            self.report(Status::Connecting);
            if let Some(socket) = self.connect() {
                self.talk(socket)?;
            }
            if self.online {
                self.online = false;
                pause = FIRST_PAUSE;
            }
            for player in self.others.drain() {
                let _ = self.events.send(Event::Left { player });
            }
            self.report(Status::Offline);
            let retry = Instant::now() + pause;
            while let Some(left) = retry.checked_duration_since(Instant::now()) {
                self.obey(left)?;
            }
            pause = (pause * 2).min(LONGEST_PAUSE);
        }
    }

    fn report(&self, status: Status) {
        let _ = self.events.send(Event::Status(status));
    }

    /// Opens the socket and asks to join.
    fn connect(&self) -> Option<WebSocket<MaybeTlsStream<TcpStream>>> {
        let url: Uri = format!("{}/play", self.relay.replacen("http", "ws", 1)).parse().ok()?;
        let port = url.port_u16().unwrap_or(if url.scheme_str() == Some("wss") { 443 } else { 80 });
        let addresses = (url.host()?.trim_matches(['[', ']']), port).to_socket_addrs().ok()?;
        let stream = addresses.into_iter().find_map(|address| TcpStream::connect_timeout(&address, CONNECT_TIMEOUT).ok())?;
        stream.set_nodelay(true).ok()?;
        stream.set_read_timeout(Some(CONNECT_TIMEOUT)).ok()?;
        stream.set_write_timeout(Some(CONNECT_TIMEOUT)).ok()?;
        let handle = stream.try_clone().ok()?;
        // The relay adds a player's id to each message it passes on.
        let limits = WebSocketConfig::default().max_message_size(Some(2 * MAX_MESSAGE_BYTES));
        let (mut socket, _) = tungstenite::client_tls_with_config(url, stream, Some(limits), None).ok()?;
        socket.send(json(&self.join)).ok()?;
        handle.set_nonblocking(true).ok()?;
        Some(socket)
    }

    /// Passes messages both ways until the connection ends.
    fn talk(&mut self, mut socket: WebSocket<MaybeTlsStream<TcpStream>>) -> Result<(), Dropped> {
        let mut pace = Pace::messages();
        let mut heard = Instant::now();
        self.outbox.clear();
        while heard.elapsed() < IDLE_TIMEOUT {
            if self.obey(TICK).is_err() {
                let _ = socket.close(None).and_then(|()| socket.flush());
                return Err(Dropped);
            }
            loop {
                match socket.read() {
                    Ok(Message::Close(_)) => return Ok(()),
                    Ok(message) => {
                        heard = Instant::now();
                        self.hear(&message);
                    }
                    Err(error) if would_block(&error) => break,
                    Err(_) => return Ok(()),
                }
            }
            let mut sent = Ok(());
            while sent.is_ok() && !self.outbox.is_empty() && pace.step() {
                sent = self.outbox.pop_front().map_or(Ok(()), |message| socket.write(json(&message)));
            }
            if sent.and_then(|()| socket.flush()).is_err_and(|error| !would_block(&error)) {
                return Ok(());
            }
        }
        Ok(())
    }

    fn hear(&mut self, message: &Message) {
        // The relay pings whoever it lets in, so any message means that the player is in.
        if !self.online {
            self.online = true;
            self.report(Status::Online);
            self.say(FromPlayer::Watch { players: self.watched.clone() });
            self.show_outfit();
        }
        let Message::Text(text) = message else { return };
        let event = match serde_json::from_str(text) {
            // Games name files after hashes, so nothing else may pass for one.
            Ok(FromRelay::Wears { player, outfit })
                if self.watched.contains(&player) && outfit.package.as_deref().is_none_or(is_hash) =>
            {
                self.others.insert(player.clone());
                Event::Wears { player, outfit }
            }
            Ok(FromRelay::Reacts { player, trigger, value }) if self.watched.contains(&player) => {
                Event::Reacts { player, trigger, value }
            }
            Ok(FromRelay::Left { player }) if self.others.remove(&player) => Event::Left { player },
            _ => return,
        };
        let _ = self.events.send(event);
    }

    /// Waits for a command and carries it out.
    fn obey(&mut self, patience: Duration) -> Result<(), Dropped> {
        match self.inbox.recv_timeout(patience) {
            Ok(Command::Watch(mut players)) => {
                players.truncate(MAX_WATCHED);
                for player in self.others.extract_if(|player| !players.contains(player)) {
                    let _ = self.events.send(Event::Left { player });
                }
                self.watched = players.clone();
                self.say(FromPlayer::Watch { players });
            }
            Ok(Command::Wear(outfit, package)) => {
                self.worn = Some((outfit, package));
                self.show_outfit();
            }
            // An event that has to wait would arrive too late to matter, but a state has to end for the others too.
            Ok(Command::React(trigger, value)) if trigger.is_state() || self.outbox.is_empty() => {
                self.say(FromPlayer::React { trigger, value });
            }
            Ok(Command::Stored(hash)) => {
                if let Some((outfit, _)) = self.worn.as_ref().filter(|(outfit, _)| outfit.package.as_ref() == Some(&hash)) {
                    self.say(FromPlayer::Wear(outfit.clone()));
                }
            }
            Ok(Command::React(..)) | Err(RecvTimeoutError::Timeout) => {}
            Ok(Command::Leave) | Err(RecvTimeoutError::Disconnected) => return Err(Dropped),
        }
        Ok(())
    }

    fn show_outfit(&mut self) {
        match &self.worn {
            Some((Outfit { package: Some(hash), .. }, Some(package))) if self.online => {
                let _ = self.uploads.send((hash.clone(), package.clone()));
            }
            Some((outfit, _)) => self.say(FromPlayer::Wear(outfit.clone())),
            _ => {}
        }
    }

    fn say(&mut self, message: FromPlayer) {
        if self.online {
            self.outbox.push_back(message);
        }
    }
}

fn json(message: &FromPlayer) -> Message {
    Message::text(serde_json::to_string(message).expect("messages are plain data"))
}

fn would_block(error: &tungstenite::Error) -> bool {
    matches!(error, tungstenite::Error::Io(error) if error.kind() == ErrorKind::WouldBlock)
}

fn upload_all(
    http: &Agent,
    relay: &str,
    packages: &Receiver<(String, Package)>,
    commands: &Sender<Command>,
    events: &Sender<Event>,
) {
    for package in packages {
        // Only the latest outfit matters.
        let (hash, bytes) = packages.try_iter().last().unwrap_or(package);
        let told = match store(http, relay, &hash, &bytes) {
            Ok(()) => commands.send(Command::Stored(hash)).is_ok(),
            Err(error) => events.send(Event::Failed { hash, reason: error.to_string() }).is_ok(),
        };
        if !told {
            return;
        }
    }
}

/// Stores bytes on the relay and returns their hash. Waits until it is done, so call it from a thread of your own.
pub fn upload(relay: &str, bytes: &[u8]) -> Result<String, String> {
    let hash = blake3::hash(bytes).to_hex().to_string();
    store(&agent(), relay.trim_end_matches('/'), &hash, bytes).map_err(|error| error.to_string())?;
    Ok(hash)
}

fn agent() -> Agent {
    Agent::config_builder()
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_per_read(Some(IDLE_TIMEOUT))
        .timeout_per_write(Some(IDLE_TIMEOUT))
        .timeout_global(Some(TRANSFER_TIMEOUT))
        .build()
        .into()
}

fn store(http: &Agent, relay: &str, hash: &str, bytes: &[u8]) -> Result<(), ureq::Error> {
    let url = &format!("{relay}/packages/{hash}");
    match http.head(url).call() {
        Err(ureq::Error::StatusCode(404)) => http.put(url).send(bytes).map(drop),
        answer => answer.map(drop),
    }
}

fn download_all(http: &Agent, relay: &str, wanted: &Receiver<String>, events: &Sender<Event>) {
    for hash in wanted {
        let event = match download(http, relay, &hash) {
            Ok(bytes) => Event::Package { hash, bytes },
            Err(error) => Event::Failed { hash, reason: error.to_string() },
        };
        if events.send(event).is_err() {
            return;
        }
    }
}

fn download(http: &Agent, relay: &str, hash: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    if !is_hash(hash) {
        return Err("not the hash of a package".into());
    }
    let mut answer = http.get(format!("{relay}/packages/{hash}")).call()?;
    let bytes = answer.body_mut().with_config().limit(MAX_PACKAGE_BYTES as u64).read_to_vec()?;
    if blake3::hash(&bytes).to_hex().as_str() != hash {
        return Err("the relay sent a different package".into());
    }
    Ok(bytes)
}
