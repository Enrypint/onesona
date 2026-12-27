//! Moves packages between the player and the relay. What does not work now is tried again later, without a word.

use std::collections::VecDeque;
use std::fmt;
use std::io::Read;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::thread::sleep;
use std::time::{Duration, Instant};

use sona::protocol::MAX_PACKAGE_BYTES;
use ureq::http::{HeaderMap, Response, StatusCode};
use ureq::{Agent, Body};

use crate::client::{Command, Event};
use crate::pace::Patience;
use crate::{IDLE_TIMEOUT, TRANSFER_TIMEOUT, USER_AGENT, is_hash, pseudonym};

pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// How long the answer to an upload may take. On a slow line, much of it is still on its way when the last byte is written.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(120);
/// How often and how long apart to try again to delete a package that is worn.
const WITHDRAWALS: u32 = 5;
const WITHDRAWAL_PAUSE: Duration = Duration::from_secs(5);

/// Hash and content.
pub type Package = (String, Arc<[u8]>);

/// Why the relay did not do what it was asked.
struct Refusal {
    reason: String,
    retry: Retry,
}

enum Retry {
    /// It would not help.
    Never,
    /// What [`Patience::next`] wants to know.
    After(Option<Duration>),
}

/// Stores bytes on the relay and returns their hash. Whoever has the [`secret`](crate::secret) can [`withdraw`] them. Waits
/// until it is done, so call it from a thread of your own.
pub fn upload(relay: &str, bytes: &[u8], secret: Option<&str>) -> Result<String, String> {
    let (relay, hash) = (relay.trim_end_matches('/'), blake3::hash(bytes).to_hex().to_string());
    let key = secret.map(|secret| pseudonym(secret, relay));
    store(&agent(), relay, key.as_deref(), &hash, bytes).map_err(|refusal| refusal.to_string())?;
    Ok(hash)
}

/// Deletes a package that this computer stored on the relay. It stays if somebody else stored it. Waits until it is done, so
/// call it from a thread of your own.
pub fn withdraw(relay: &str, hash: &str, secret: &str) -> Result<(), String> {
    let (http, relay) = (agent(), relay.trim_end_matches('/'));
    let deed = deed(&pseudonym(secret, relay), hash);
    for _ in 0..WITHDRAWALS {
        let request = http.delete(format!("{relay}/packages/{hash}")).header("Authorization", format!("Bearer {deed}"));
        let answer = request.call().map_err(|error| error.to_string())?;
        match answer.status().as_u16() {
            // A game that still shows it needs a moment to notice.
            409 => sleep(WITHDRAWAL_PAUSE),
            200..300 | 404 => return Ok(()),
            _ => return self::answer(Ok(answer)).map(drop).map_err(|refusal| refusal.to_string()),
        }
    }
    Err("somebody wears it".into())
}

/// Proves that a computer stored a package. Different for each, so that nobody sees which belong together.
fn deed(key: &str, hash: &str) -> String {
    pseudonym(&format!("package {key}"), hash)
}

pub fn agent() -> Agent {
    Agent::config_builder()
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_per_read(Some(IDLE_TIMEOUT))
        .timeout_per_write(Some(IDLE_TIMEOUT))
        .timeout_global(Some(TRANSFER_TIMEOUT))
        .http_status_as_error(false)
        .user_agent(USER_AGENT)
        .build()
        .into()
}

/// How long an answer asks to wait.
pub fn asked_pause(headers: &HeaderMap) -> Duration {
    let seconds = headers.get("retry-after").and_then(|value| value.to_str().ok()?.parse().ok());
    Duration::from_secs(seconds.unwrap_or(0))
}

/// Uploads one package after the other until nobody listens. Only the latest matters.
pub fn upload_all(
    http: &Agent,
    relay: &str,
    key: Option<&str>,
    packages: &Receiver<Package>,
    commands: &Sender<Command>,
    events: &Sender<Event>,
) -> Option<()> {
    let mut patience = Patience::default();
    let mut waiting = None;
    loop {
        let package = waiting.take().or_else(|| packages.recv().ok())?;
        let (hash, bytes) = packages.try_iter().last().unwrap_or(package);
        match store(http, relay, key, &hash, &bytes) {
            Ok(()) => {
                patience = Patience::default();
                commands.send(Command::Stored(hash)).ok()?;
            }
            Err(Refusal { retry: Retry::Never, reason }) => events.send(Event::Failed { hash, reason }).ok()?,
            Err(Refusal { retry: Retry::After(answer), .. }) => {
                let until = Instant::now() + patience.next(answer);
                waiting = Some((hash.clone(), bytes));
                // Another avatar may be on the relay already, so it need not wait for this one.
                while waiting.as_ref().is_some_and(|(latest, _)| *latest == hash)
                    && let Some(newer) = receive_until(packages, until)?
                {
                    waiting = Some(newer);
                }
            }
        }
    }
}

/// Downloads packages until nobody listens. One that has to wait goes to the back of the queue.
pub fn download_all(http: &Agent, relay: &str, wanted: &Receiver<String>, events: &Sender<Event>) -> Option<()> {
    let mut patience = Patience::default();
    // Each with the part that has already arrived.
    let mut queue = VecDeque::new();
    loop {
        if queue.is_empty() {
            queue.push_back((wanted.recv().ok()?, Vec::new()));
        }
        let (hash, mut bytes) = queue.pop_front()?;
        let before = bytes.len();
        let answer = download(http, relay, &hash, &mut bytes);
        if bytes.len() > before {
            patience = Patience::default();
        }
        let event = match answer {
            Ok(()) => Event::Package { hash, bytes },
            Err(Refusal { retry: Retry::Never, reason }) => Event::Failed { hash, reason },
            Err(Refusal { retry: Retry::After(answer), .. }) => {
                queue.push_back((hash, bytes));
                let until = Instant::now() + patience.next(answer);
                while let Some(another) = receive_until(wanted, until)? {
                    queue.push_back((another, Vec::new()));
                }
                continue;
            }
        };
        events.send(event).ok()?;
        queue.extend(wanted.try_iter().map(|hash| (hash, Vec::new())));
    }
}

/// Waits for something to arrive. Ends with `None` when the other side is gone.
fn receive_until<T>(inbox: &Receiver<T>, until: Instant) -> Option<Option<T>> {
    match inbox.recv_timeout(until.saturating_duration_since(Instant::now())) {
        Ok(item) => Some(Some(item)),
        Err(RecvTimeoutError::Timeout) => Some(None),
        Err(RecvTimeoutError::Disconnected) => None,
    }
}

fn store(http: &Agent, relay: &str, key: Option<&str>, hash: &str, bytes: &[u8]) -> Result<(), Refusal> {
    let url = &format!("{relay}/packages/{hash}");
    let request = http.put(url).config().timeout_per_read(Some(ANSWER_TIMEOUT)).build();
    let mut request = request.header("Expect", "100-continue");
    if let Some(key) = key {
        request = request.header("Authorization", format!("Bearer {}", deed(key, hash)));
    }
    match answer(http.head(url).call()) {
        // It is not there, or the relay does not want it, and this answer says why. It comes before the bytes are sent.
        Err(Refusal { retry: Retry::Never, .. }) => answer(request.send(bytes)).map(drop),
        answer => answer.map(drop),
    }
}

/// Adds what is missing to `bytes`, which keeps what arrived when the connection breaks off.
fn download(http: &Agent, relay: &str, hash: &str, bytes: &mut Vec<u8>) -> Result<(), Refusal> {
    let never = |reason: &str| Refusal { reason: reason.into(), retry: Retry::Never };
    if !is_hash(hash) {
        return Err(never("not the hash of a package"));
    }
    let mut request = http.get(format!("{relay}/packages/{hash}"));
    if !bytes.is_empty() {
        request = request.header("Range", format!("bytes={}-", bytes.len()));
    }
    let mut answer = answer(request.call())?;
    if answer.status() != StatusCode::PARTIAL_CONTENT {
        bytes.clear();
    }
    let room = (MAX_PACKAGE_BYTES + 1 - bytes.len()) as u64;
    let read = answer.body_mut().as_reader().take(room).read_to_end(bytes);
    if blake3::hash(bytes).to_hex().as_str() == hash {
        return Ok(());
    }
    if bytes.len() > MAX_PACKAGE_BYTES {
        return Err(never("the relay sent more than a package may hold"));
    }
    read.map_err(|error| Refusal { reason: error.to_string(), retry: Retry::After(None) })?;
    Err(never("the relay sent a different package"))
}

fn answer(answer: Result<Response<Body>, ureq::Error>) -> Result<Response<Body>, Refusal> {
    let mut answer = answer?;
    let status = answer.status();
    if status.is_success() {
        return Ok(answer);
    }
    let passes = status.is_server_error() || matches!(status.as_u16(), 408 | 429);
    let retry = if passes { Retry::After(Some(asked_pause(answer.headers()))) } else { Retry::Never };
    let text = answer.body_mut().with_config().limit(1000).read_to_string().unwrap_or_default();
    let reason = if text.is_empty() { format!("the relay answered {status}") } else { text };
    Err(Refusal { reason, retry })
}

impl From<ureq::Error> for Refusal {
    fn from(error: ureq::Error) -> Self {
        Self { reason: error.to_string(), retry: Retry::After(None) }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.reason)
    }
}
