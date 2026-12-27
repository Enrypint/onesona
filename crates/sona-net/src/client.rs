//! The player's side: a handle that never blocks the game, and the threads that do the waiting.
//!
//! One thread keeps the WebSocket alive, one uploads and one downloads, so a large package never delays a message.
//! When the relay is away, all of them try again after pauses that grow to minutes.

use std::collections::{HashMap, VecDeque};
use std::io::ErrorKind;
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use sona::Trigger;
use sona::protocol::{FromPlayer, FromRelay, Outfit};
use tungstenite::handshake::HandshakeError;
use tungstenite::http::Uri;
use tungstenite::protocol::WebSocketConfig;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{ClientRequestBuilder, Message, WebSocket};

use crate::pace::{Allowance, Patience};
use crate::transfer::{self, CONNECT_TIMEOUT, Package};
use crate::{IDLE_TIMEOUT, MAX_MESSAGE_BYTES, MAX_WATCHED, REPLACED, TAKEN, USER_AGENT, is_hash, pseudonym};

/// A connection that lasts this long was a good one. Shorter ones do not end the growing of the pauses.
const GOOD_CONNECTION: Duration = Duration::from_secs(60);
/// How often the socket is checked for messages. Shorter than a frame, so nobody sees the delay.
const TICK: Duration = Duration::from_millis(15);

/// Players keep their avatars this long while the relay is away, and those who were out of sight get theirs back at once.
const MEMORY: Duration = Duration::from_secs(600);
/// How long a player may take to come back after one of the two lost the connection.
const RETURN: Duration = Duration::from_secs(30);
/// Whoever returns first only says that they are here. What they wear follows within this time.
const GREETING: Duration = Duration::from_secs(5);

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
    /// Nothing is known about the player any more: they left, one of the two no longer names the other, or the connection was
    /// lost for long.
    Left {
        player: String,
    },
    Package {
        hash: String,
        bytes: Vec<u8>,
    },
    /// The relay will never give out this package, or never take it if it is the player's own.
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
    /// The relay knows this player from another computer and lets nobody else in.
    Taken,
}

pub enum Command {
    Watch(Vec<String>),
    Wear(Outfit, Option<Arc<[u8]>>),
    React(Trigger, f32),
    /// The relay has the package with this hash.
    Stored(String),
    Leave,
}

impl Client {
    /// `relay` is an http(s) address. The client connects in the background and again whenever the connection is lost.
    /// The relay keeps the player's id for whoever knows the [`secret`](crate::secret). With a `code`, players only meet others
    /// with the same one, and the relay cannot find out who they are, because it never hears of the code.
    pub fn join(relay: &str, player: &str, secret: Option<String>, code: &str) -> Self {
        let (commands, inbox) = channel();
        let (fetches, wanted) = channel();
        let (events, news) = channel();
        let (uploads, packages) = channel();
        let relay = relay.trim_end_matches('/').to_owned();
        let http = transfer::agent();
        let key = secret.map(|secret| pseudonym(&secret, &relay));
        let player = known_as(player, code);
        thread::spawn({
            let (http, relay, events) = (http.clone(), relay.clone(), events.clone());
            move || transfer::download_all(&http, &relay, &wanted, &events)
        });
        thread::spawn({
            let (relay, key, commands, events) = (relay.clone(), key.clone(), commands.clone(), events.clone());
            move || transfer::upload_all(&http, &relay, key.as_deref(), &packages, &commands, &events)
        });
        // Different for every relay and name, so that nobody can use it elsewhere or see that two names are one person.
        let secret = key.map(|key| pseudonym(&key, &player));
        let join = FromPlayer::Join { player };
        let link = Link {
            relay,
            join,
            secret,
            code: code.to_owned(),
            inbox,
            events,
            uploads,
            online: false,
            watched: HashMap::new(),
            worn: None,
            stored: None,
            outbox: VecDeque::new(),
            others: HashMap::new(),
            memory: HashMap::new(),
        };
        thread::spawn(move || link.run());
        Self { commands, fetches, events: Mutex::new(news) }
    }

    /// Names the players who are here, instead of those named before. The relay tells two players about each other only while
    /// both name the other. Only the first 256 count.
    pub fn watch(&self, players: Vec<String>) {
        let _ = self.commands.send(Command::Watch(players));
    }

    /// Shows an outfit to the players who are here, now and after every reconnect. The package goes to the relay when the first
    /// of them turns up, and they see the outfit once it is there.
    pub fn wear(&self, outfit: Outfit, package: Option<Arc<[u8]>>) {
        let _ = self.commands.send(Command::Wear(outfit, package));
    }

    /// Tells the players who are here about something that just happened. While offline it is forgotten.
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
    secret: Option<String>,
    code: String,
    inbox: Receiver<Command>,
    events: Sender<Event>,
    uploads: Sender<Package>,
    online: bool,
    /// The players who are here: what the game calls them, by what the relay calls them.
    watched: HashMap<String, String>,
    worn: Option<(Outfit, Option<Arc<[u8]>>)>,
    /// The package that the relay keeps because this player wears it.
    stored: Option<String>,
    /// What the relay's pace holds back.
    outbox: VecDeque<FromPlayer>,
    /// The watched players that the relay has told about, as it calls them, and what they wear.
    others: HashMap<String, Outfit>,
    /// What players wore when the relay last told about them, and until when that counts. The game shows it on those who are
    /// watched.
    memory: HashMap<String, (Outfit, Instant)>,
}

/// What the relay calls a player.
fn known_as(player: &str, code: &str) -> String {
    if code.is_empty() { player.to_owned() } else { pseudonym(code, player) }
}

impl Link {
    fn run(mut self) -> Result<(), Dropped> {
        let mut patience = Patience::default();
        loop {
            self.report(Status::Connecting);
            let start = Instant::now();
            let (status, answer) = match self.connect() {
                Ok(socket) => self.talk(socket)?,
                Err(answer) => (Status::Offline, answer),
            };
            if self.online && start.elapsed() > GOOD_CONNECTION {
                patience = Patience::default();
            }
            self.online = false;
            self.stored = None;
            for (player, outfit) in std::mem::take(&mut self.others) {
                self.remember(player, outfit, MEMORY);
            }
            self.report(status);
            let retry = Instant::now() + patience.next(answer);
            while let Some(left) = retry.checked_duration_since(Instant::now()) {
                self.obey(left.min(GREETING))?;
            }
        }
    }

    fn report(&self, status: Status) {
        let _ = self.events.send(Event::Status(status));
    }

    /// Opens the socket and asks to join. Otherwise returns how long the relay wants to be left alone, if it answered at all.
    fn connect(&self) -> Result<WebSocket<MaybeTlsStream<TcpStream>>, Option<Duration>> {
        let url: Option<Uri> = format!("{}/play", self.relay.replacen("http", "ws", 1)).parse().ok();
        let (url, stream) = url.and_then(|url| Some((url.clone(), open(&url)?))).ok_or(None)?;
        let handle = stream.try_clone().map_err(|_| None)?;
        let mut request = ClientRequestBuilder::new(url).with_header("User-Agent", USER_AGENT);
        if let Some(secret) = &self.secret {
            request = request.with_header("Authorization", format!("Bearer {secret}"));
        }
        // The relay adds a player's id to each message it passes on.
        let most = Some(2 * MAX_MESSAGE_BYTES);
        let limits = WebSocketConfig::default().max_message_size(most).max_frame_size(most);
        let (mut socket, _) =
            tungstenite::client_tls_with_config(request, stream, Some(limits), None).map_err(|error| match error {
                HandshakeError::Failure(tungstenite::Error::Http(answer)) => Some(transfer::asked_pause(answer.headers())),
                _ => None,
            })?;
        socket.send(json(&self.join)).map_err(|_| None)?;
        handle.set_nonblocking(true).map_err(|_| None)?;
        Ok(socket)
    }

    /// Passes messages both ways until the connection ends. Returns what to say about that and how long to stay away, if the relay
    /// ended it.
    fn talk(&mut self, mut socket: WebSocket<MaybeTlsStream<TcpStream>>) -> Result<(Status, Option<Duration>), Dropped> {
        const BROKEN: (Status, Option<Duration>) = (Status::Offline, None);
        let mut pace = Allowance::messages();
        let mut heard = Instant::now();
        self.outbox.clear();
        while heard.elapsed() < IDLE_TIMEOUT {
            if self.obey(TICK).is_err() {
                let _ = socket.close(None).and_then(|()| socket.flush());
                return Err(Dropped);
            }
            loop {
                match socket.read() {
                    // The player is in the same game twice. If both came back at once, they would throw each other out for ever.
                    Ok(Message::Close(Some(reason))) if u16::from(reason.code) == REPLACED => {
                        return Ok((Status::Offline, Some(Patience::LONGEST)));
                    }
                    Ok(Message::Close(Some(reason))) if u16::from(reason.code) == TAKEN => {
                        return Ok((Status::Taken, Some(Patience::LONGEST)));
                    }
                    Ok(Message::Close(_)) => return Ok((Status::Offline, Some(Duration::ZERO))),
                    Ok(message) => {
                        heard = Instant::now();
                        self.hear(&message);
                    }
                    Err(error) if would_block(&error) => break,
                    Err(_) => return Ok(BROKEN),
                }
            }
            let mut sent = Ok(());
            while sent.is_ok() && !self.outbox.is_empty() && pace.take(1).is_ok() {
                sent = self.outbox.pop_front().map_or(Ok(()), |message| socket.write(json(&message)));
            }
            if sent.and_then(|()| socket.flush()).is_err_and(|error| !would_block(&error)) {
                return Ok(BROKEN);
            }
        }
        Ok(BROKEN)
    }

    fn hear(&mut self, message: &Message) {
        // The relay pings whoever it lets in, so any message means that the player is in.
        if !self.online {
            self.online = true;
            self.report(Status::Online);
            let soon = Instant::now() + RETURN;
            self.memory.iter_mut().filter(|(player, _)| self.watched.contains_key(*player)).for_each(|(_, (_, until))| {
                *until = soon.min(*until);
            });
            self.say(FromPlayer::Watch { players: self.watched.keys().cloned().collect() });
            self.show_outfit();
        }
        let Message::Text(text) = message else { return };
        let Ok(news) = serde_json::from_str(text) else { return };
        let (FromRelay::Wears { player, .. } | FromRelay::Reacts { player, .. } | FromRelay::Left { player, .. }) = &news;
        if matches!(&self.join, FromPlayer::Join { player: me } if me == player) {
            self.stored = None;
            return self.show_outfit();
        }
        let Some(name) = self.watched.get(player).cloned() else { return };
        let event = match news {
            // Games name files after hashes, so nothing else may pass for one.
            FromRelay::Wears { outfit, .. } if !outfit.package.as_deref().is_none_or(is_hash) => return,
            FromRelay::Wears { player, outfit } => {
                let was_alone = self.others.is_empty();
                self.others.insert(player.clone(), outfit.clone());
                if was_alone {
                    self.show_outfit();
                }
                if outfit == Outfit::default()
                    && let Some((_, until)) = self.memory.get_mut(&player)
                {
                    *until = (Instant::now() + GREETING).min(*until);
                    return;
                }
                self.memory.remove(&player);
                Event::Wears { player: name, outfit }
            }
            FromRelay::Reacts { trigger, value, .. } => Event::Reacts { player: name, trigger, value },
            FromRelay::Left { player, lost } => {
                let known = self.others.remove(&player);
                if lost {
                    return known.into_iter().for_each(|outfit| self.remember(player.clone(), outfit, RETURN));
                }
                if self.memory.remove(&player).is_none() && known.is_none() {
                    return;
                }
                Event::Left { player: name }
            }
        };
        let _ = self.events.send(event);
    }

    /// Keeps what a player wears for a while. Somebody who has only greeted may have an older outfit that still counts.
    fn remember(&mut self, player: String, outfit: Outfit, time: Duration) {
        if outfit != Outfit::default() {
            // Nobody burns or sleeps for that long.
            self.memory.insert(player, (Outfit { states: Vec::new(), ..outfit }, Instant::now() + time));
        }
    }

    /// Takes the avatars off those who did not come back.
    fn forget(&mut self) {
        let now = Instant::now();
        for (player, _) in self.memory.extract_if(|_, (_, until)| *until < now) {
            if let Some(name) = self.watched.get(&player) {
                let _ = self.events.send(Event::Left { player: name.clone() });
            }
        }
    }

    /// Waits for a command and carries it out.
    fn obey(&mut self, patience: Duration) -> Result<(), Dropped> {
        self.forget();
        match self.inbox.recv_timeout(patience) {
            Ok(Command::Watch(mut players)) => {
                players.truncate(MAX_WATCHED);
                let watched: HashMap<_, _> = players.into_iter().map(|player| (known_as(&player, &self.code), player)).collect();
                let gone: Vec<_> = self.others.extract_if(|player, _| !watched.contains_key(player)).collect();
                for (player, outfit) in gone {
                    let _ = self.events.send(Event::Left { player: self.watched[&player].clone() });
                    self.remember(player, outfit, MEMORY);
                }
                for (player, name) in watched.iter().filter(|(player, _)| !self.watched.contains_key(*player)) {
                    if let Some((outfit, until)) = self.memory.get_mut(player) {
                        let _ = self.events.send(Event::Wears { player: name.clone(), outfit: outfit.clone() });
                        *until = (Instant::now() + if self.online { RETURN } else { MEMORY }).min(*until);
                    }
                }
                self.watched = watched;
                self.say(FromPlayer::Watch { players: self.watched.keys().cloned().collect() });
            }
            Ok(Command::Wear(outfit, package)) => {
                self.worn = Some((outfit, package));
                self.show_outfit();
            }
            // An event that has to wait would arrive too late to matter.
            Ok(Command::React(trigger, value)) if self.outbox.is_empty() => self.say(FromPlayer::React { trigger, value }),
            Ok(Command::Stored(hash)) => {
                let is_worn = self.worn.as_ref().is_some_and(|(outfit, _)| outfit.package.as_ref() == Some(&hash));
                if is_worn && self.online && !self.others.is_empty() {
                    self.stored = Some(hash);
                    self.show_outfit();
                }
            }
            Ok(Command::React(..)) | Err(RecvTimeoutError::Timeout) => {}
            Ok(Command::Leave) | Err(RecvTimeoutError::Disconnected) => return Err(Dropped),
        }
        Ok(())
    }

    /// Nobody needs the avatar before another player of Sona is here, so until then it stays on this computer. The relay only
    /// hears that this player wears none. That is a greeting too: it tells the others that somebody is here.
    fn show_outfit(&mut self) {
        if self.others.is_empty() {
            self.stored = None;
            return self.say(FromPlayer::Wear(Outfit::default()));
        }
        match &self.worn {
            Some((Outfit { package: Some(hash), .. }, Some(package))) if self.online && self.stored.as_ref() != Some(hash) => {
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

fn open(url: &Uri) -> Option<TcpStream> {
    let port = url.port_u16().unwrap_or(if url.scheme_str() == Some("wss") { 443 } else { 80 });
    let mut addresses: Vec<_> = (url.host()?.trim_matches(['[', ']']), port).to_socket_addrs().ok()?.collect();
    // Where one of the two kinds is broken, it is the new one.
    addresses.sort_by_key(SocketAddr::is_ipv6);
    let stream = addresses.into_iter().find_map(|address| TcpStream::connect_timeout(&address, CONNECT_TIMEOUT).ok())?;
    stream.set_nodelay(true).ok()?;
    stream.set_read_timeout(Some(CONNECT_TIMEOUT)).ok()?;
    stream.set_write_timeout(Some(CONNECT_TIMEOUT)).ok()?;
    Some(stream)
}

fn json(message: &FromPlayer) -> Message {
    Message::text(serde_json::to_string(message).expect("messages are plain data"))
}

fn would_block(error: &tungstenite::Error) -> bool {
    matches!(error, tungstenite::Error::Io(error) if error.kind() == ErrorKind::WouldBlock)
}
