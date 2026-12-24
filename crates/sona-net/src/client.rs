//! The player's side: a handle that never blocks the game, and the threads that do the waiting.
//!
//! One thread keeps the WebSocket alive, one uploads and one downloads, so a large package never delays a message.
//! When the relay is away, all of them try again after pauses that grow to minutes.

use std::collections::{HashSet, VecDeque};
use std::io::ErrorKind;
use std::net::{TcpStream, ToSocketAddrs};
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
use crate::{IDLE_TIMEOUT, MAX_MESSAGE_BYTES, MAX_WATCHED, REPLACED, is_hash, pseudonym};

/// A connection that lasts this long was a good one. Shorter ones do not end the growing of the pauses.
const GOOD_CONNECTION: Duration = Duration::from_secs(60);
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
    /// Nothing is known about the player any more: they left, one of the two no longer names the other, or the connection was
    /// lost.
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
    /// The relay keeps the player's id for whoever knows the [`secret`](crate::secret).
    pub fn join(relay: &str, player: &str, secret: Option<String>) -> Self {
        let (commands, inbox) = channel();
        let (fetches, wanted) = channel();
        let (events, news) = channel();
        let (uploads, packages) = channel();
        let relay = relay.trim_end_matches('/').to_owned();
        let http = transfer::agent();
        thread::spawn({
            let (http, relay, events) = (http.clone(), relay.clone(), events.clone());
            move || transfer::download_all(&http, &relay, &wanted, &events)
        });
        thread::spawn({
            let (relay, commands, events) = (relay.clone(), commands.clone(), events.clone());
            move || transfer::upload_all(&http, &relay, &packages, &commands, &events)
        });
        let join = FromPlayer::Join { player: player.to_owned() };
        // Different for every relay and name, so that nobody can use it elsewhere or see that two names are one person.
        let secret = secret.map(|secret| pseudonym(&pseudonym(&secret, &relay), player));
        let link = Link {
            relay,
            join,
            secret,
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

    /// Names the players who are here, instead of those named before. The relay tells two players about each other only while
    /// both name the other. Only the first 256 count.
    pub fn watch(&self, players: Vec<String>) {
        let _ = self.commands.send(Command::Watch(players));
    }

    /// Shows an outfit to the players who are here, now and after every reconnect. They keep seeing the previous one until
    /// the relay has the package.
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
    inbox: Receiver<Command>,
    events: Sender<Event>,
    uploads: Sender<Package>,
    online: bool,
    watched: Vec<String>,
    worn: Option<(Outfit, Option<Arc<[u8]>>)>,
    /// What the relay's pace holds back.
    outbox: VecDeque<FromPlayer>,
    /// The watched players whose outfit the game knows.
    others: HashSet<String>,
}

impl Link {
    fn run(mut self) -> Result<(), Dropped> {
        let mut patience = Patience::default();
        loop {
            self.report(Status::Connecting);
            let start = Instant::now();
            let asked = match self.connect() {
                Ok(socket) => self.talk(socket)?,
                Err(asked) => asked,
            };
            if self.online && start.elapsed() > GOOD_CONNECTION {
                patience = Patience::default();
            }
            self.online = false;
            for player in self.others.drain() {
                let _ = self.events.send(Event::Left { player });
            }
            self.report(Status::Offline);
            let retry = Instant::now() + patience.next(asked);
            while let Some(left) = retry.checked_duration_since(Instant::now()) {
                self.obey(left)?;
            }
        }
    }

    fn report(&self, status: Status) {
        let _ = self.events.send(Event::Status(status));
    }

    /// Opens the socket and asks to join. Otherwise returns how long the relay wants to be left alone.
    fn connect(&self) -> Result<WebSocket<MaybeTlsStream<TcpStream>>, Duration> {
        let url: Option<Uri> = format!("{}/play", self.relay.replacen("http", "ws", 1)).parse().ok();
        let (url, stream) = url.and_then(|url| Some((url.clone(), open(&url)?))).ok_or(Duration::ZERO)?;
        let handle = stream.try_clone().map_err(|_| Duration::ZERO)?;
        let mut request = ClientRequestBuilder::new(url);
        if let Some(secret) = &self.secret {
            request = request.with_header("Authorization", format!("Bearer {secret}"));
        }
        // The relay adds a player's id to each message it passes on.
        let limits = WebSocketConfig::default().max_message_size(Some(2 * MAX_MESSAGE_BYTES));
        let (mut socket, _) =
            tungstenite::client_tls_with_config(request, stream, Some(limits), None).map_err(|error| match error {
                HandshakeError::Failure(tungstenite::Error::Http(answer)) => transfer::asked_pause(answer.headers()),
                _ => Duration::ZERO,
            })?;
        socket.send(json(&self.join)).map_err(|_| Duration::ZERO)?;
        handle.set_nonblocking(true).map_err(|_| Duration::ZERO)?;
        Ok(socket)
    }

    /// Passes messages both ways until the connection ends. Returns how long to stay away.
    fn talk(&mut self, mut socket: WebSocket<MaybeTlsStream<TcpStream>>) -> Result<Duration, Dropped> {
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
                    Ok(Message::Close(Some(reason))) if u16::from(reason.code) == REPLACED => return Ok(Patience::LONGEST),
                    Ok(Message::Close(_)) => return Ok(Duration::ZERO),
                    Ok(message) => {
                        heard = Instant::now();
                        self.hear(&message);
                    }
                    Err(error) if would_block(&error) => break,
                    Err(_) => return Ok(Duration::ZERO),
                }
            }
            let mut sent = Ok(());
            while sent.is_ok() && !self.outbox.is_empty() && pace.take(1).is_ok() {
                sent = self.outbox.pop_front().map_or(Ok(()), |message| socket.write(json(&message)));
            }
            if sent.and_then(|()| socket.flush()).is_err_and(|error| !would_block(&error)) {
                return Ok(Duration::ZERO);
            }
        }
        Ok(Duration::ZERO)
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

fn open(url: &Uri) -> Option<TcpStream> {
    let port = url.port_u16().unwrap_or(if url.scheme_str() == Some("wss") { 443 } else { 80 });
    let addresses = (url.host()?.trim_matches(['[', ']']), port).to_socket_addrs().ok()?;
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
