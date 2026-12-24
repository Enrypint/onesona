//! Moves packages between the player and the relay. What does not work now is tried again later, without a word.

use std::collections::VecDeque;
use std::fmt;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use sona::protocol::MAX_PACKAGE_BYTES;
use ureq::http::{HeaderMap, Response};
use ureq::{Agent, Body};

use crate::client::{Command, Event};
use crate::pace::Patience;
use crate::{IDLE_TIMEOUT, TRANSFER_TIMEOUT, is_hash};

pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

/// Hash and content.
pub type Package = (String, Arc<[u8]>);

/// Why the relay did not do what it was asked.
struct Refusal {
    reason: String,
    /// How long to wait at least before asking again, or nothing when that is pointless.
    wait: Option<Duration>,
}

/// Stores bytes on the relay and returns their hash. Waits until it is done, so call it from a thread of your own.
pub fn upload(relay: &str, bytes: &[u8]) -> Result<String, String> {
    let hash = blake3::hash(bytes).to_hex().to_string();
    store(&agent(), relay.trim_end_matches('/'), &hash, bytes).map_err(|refusal| refusal.to_string())?;
    Ok(hash)
}

pub fn agent() -> Agent {
    Agent::config_builder()
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_per_read(Some(IDLE_TIMEOUT))
        .timeout_per_write(Some(IDLE_TIMEOUT))
        .timeout_global(Some(TRANSFER_TIMEOUT))
        .http_status_as_error(false)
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
    packages: &Receiver<Package>,
    commands: &Sender<Command>,
    events: &Sender<Event>,
) -> Option<()> {
    let mut patience = Patience::default();
    let mut waiting = None;
    loop {
        let package = waiting.take().or_else(|| packages.recv().ok())?;
        let (hash, bytes) = packages.try_iter().last().unwrap_or(package);
        match store(http, relay, &hash, &bytes) {
            Ok(()) => {
                patience = Patience::default();
                commands.send(Command::Stored(hash)).ok()?;
            }
            Err(Refusal { wait: None, reason, .. }) => events.send(Event::Failed { hash, reason }).ok()?,
            Err(Refusal { wait: Some(asked), .. }) => {
                let until = Instant::now() + patience.next(asked);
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
    let mut queue = VecDeque::new();
    loop {
        if queue.is_empty() {
            queue.push_back(wanted.recv().ok()?);
        }
        let hash = queue.pop_front()?;
        let event = match download(http, relay, &hash) {
            Ok(bytes) => {
                patience = Patience::default();
                Event::Package { hash, bytes }
            }
            Err(Refusal { wait: None, reason, .. }) => Event::Failed { hash, reason },
            Err(Refusal { wait: Some(asked), .. }) => {
                queue.push_back(hash);
                let until = Instant::now() + patience.next(asked);
                while let Some(another) = receive_until(wanted, until)? {
                    queue.push_back(another);
                }
                continue;
            }
        };
        events.send(event).ok()?;
        queue.extend(wanted.try_iter());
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

fn store(http: &Agent, relay: &str, hash: &str, bytes: &[u8]) -> Result<(), Refusal> {
    let url = &format!("{relay}/packages/{hash}");
    match answer(http.head(url).call()) {
        // It is not there, or the relay does not want it, and this answer says why. It comes before the bytes are sent.
        Err(Refusal { wait: None, .. }) => answer(http.put(url).header("Expect", "100-continue").send(bytes)).map(drop),
        answer => answer.map(drop),
    }
}

fn download(http: &Agent, relay: &str, hash: &str) -> Result<Vec<u8>, Refusal> {
    let never = |reason: &str| Refusal { reason: reason.into(), wait: None };
    if !is_hash(hash) {
        return Err(never("not the hash of a package"));
    }
    let mut answer = answer(http.get(format!("{relay}/packages/{hash}")).call())?;
    let bytes = answer.body_mut().with_config().limit(MAX_PACKAGE_BYTES as u64).read_to_vec().map_err(|error| match error {
        ureq::Error::BodyExceedsLimit(_) => never("the relay sent more than a package may hold"),
        error => error.into(),
    })?;
    if blake3::hash(&bytes).to_hex().as_str() != hash {
        return Err(never("the relay sent a different package"));
    }
    Ok(bytes)
}

fn answer(answer: Result<Response<Body>, ureq::Error>) -> Result<Response<Body>, Refusal> {
    let mut answer = answer?;
    let status = answer.status();
    if status.is_success() {
        return Ok(answer);
    }
    let passes = status.is_server_error() || matches!(status.as_u16(), 408 | 429);
    let wait = passes.then(|| asked_pause(answer.headers()));
    let text = answer.body_mut().with_config().limit(1000).read_to_string().unwrap_or_default();
    let reason = if text.is_empty() { format!("the relay answered {status}") } else { text };
    Err(Refusal { reason, wait })
}

impl From<ureq::Error> for Refusal {
    fn from(error: ureq::Error) -> Self {
        Self { reason: error.to_string(), wait: Some(Duration::ZERO) }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.reason)
    }
}
