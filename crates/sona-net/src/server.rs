//! The relay: it tells players who meet about each other and keeps the packages they wear.
//!
//! It keeps no log. Nothing it writes contains an address or a player id.

use std::io;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::ws::{CloseFrame, Message, WebSocketUpgrade, close_code};
use axum::extract::{Path, Request, State};
use axum::http::header::{AUTHORIZATION, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_SECURITY_POLICY, X_CONTENT_TYPE_OPTIONS};
use axum::http::{HeaderMap, Method, StatusCode};
use axum::middleware::map_response_with_state;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::serve::ListenerExt;
use futures_util::{Sink, SinkExt, Stream, StreamExt};
use sona::protocol::FromPlayer;
use tokio::net::TcpListener;
use tokio::sync::{Semaphore, mpsc};
use tokio::task::spawn_blocking;
use tokio::time::{Instant, interval, sleep, timeout};
use tower_http::cors::{Any, CorsLayer};
use tower_http::services::ServeFile;

use crate::check;
use crate::claims::Claims;
use crate::limits::{Address, Limits, MINUTE, Refusal};
use crate::pace::Allowance;
use crate::presence::{Presence, Visit, key};
use crate::storage::Storage;
use crate::{IDLE_TIMEOUT, MAX_MESSAGE_BYTES, MAX_WATCHED, TAKEN, TRANSFER_TIMEOUT};

/// More would need another look at the memory, so they are asked to come back later.
const MAX_PLAYERS: usize = 10_000;
/// Two may get lost before a connection counts as dead.
const PING_INTERVAL: Duration = Duration::from_secs(5);
/// An outfit with all its toggles and any reaction fit in here. Only lists of watched players are longer.
const MAX_NEWS_BYTES: usize = 1024;
const MAX_ID_BYTES: usize = 64;
/// A list of all watched players takes the relay as long as this many small messages.
const PART_BYTES: usize = 4 << 10;

pub struct Settings {
    pub folder: PathBuf,
    /// The file with the secret for [`Claims`].
    pub secret: PathBuf,
    /// Most bytes of packages in the folder.
    pub budget: u64,
    /// Where people can report an avatar.
    pub contact: String,
    /// This program, which checks uploads in a second process.
    pub program: PathBuf,
    /// How many uploads to check at the same time.
    pub checks: usize,
    /// How often the relay looks after what players wear.
    pub tidy_every: Duration,
}

struct Relay {
    settings: Settings,
    presence: Mutex<Presence>,
    limits: Limits,
    storage: Storage,
    claims: Claims,
    /// Every check has a turn, because each may take a lot of memory.
    turns: Semaphore,
    numbers: Numbers,
}

/// What [`health`] shows. All but the last two count from the start.
#[derive(Default)]
struct Numbers {
    messages: AtomicU64,
    uploads: AtomicU64,
    downloaded: AtomicU64,
    refused: AtomicU64,
    packages: AtomicU64,
    stored: AtomicU64,
}

pub async fn serve(listener: TcpListener, settings: Settings) -> io::Result<()> {
    let relay = Arc::new(Relay {
        presence: Mutex::default(),
        limits: Limits::new(),
        storage: Storage::open(&settings.folder, settings.budget)?,
        claims: Claims::open(&settings.folder, &settings.secret)?,
        turns: Semaphore::new(settings.checks),
        numbers: Numbers::default(),
        settings,
    });
    tokio::spawn(tidy(relay.clone()));
    let app = Router::new()
        .route("/", get(about))
        .route("/health", get(health))
        .route("/play", get(play))
        .route("/packages/{hash}", get(download).put(upload).delete(withdraw))
        .layer(CorsLayer::new().allow_origin(Any).allow_methods(Method::GET))
        .layer(map_response_with_state(relay.clone(), count_refusals))
        .with_state(relay)
        .into_make_service_with_connect_info::<SocketAddr>();
    let listener = listener.tap_io(|stream| {
        let _ = stream.set_nodelay(true);
    });
    axum::serve(listener, app).await
}

/// Tells people who open the address in a browser what this is, and where to report an avatar.
async fn about(State(relay): State<Arc<Relay>>) -> String {
    let contact = &relay.settings.contact;
    format!(
        "This is a relay for Onesona. It passes avatars between players.\n\n\
         To report an avatar, write to {contact} and attach its file, or send the file's name. \
         The avatars you met are in the folder `shared` next to Sona's avatars folder, the latest ones last by date.\n"
    )
}

/// A few numbers for a person or a monitor. None of them needs the disk, because everybody can ask as often as they like.
async fn health(State(relay): State<Arc<Relay>>) -> String {
    let players = relay.presence().len();
    let Numbers { messages, uploads, downloaded, refused, packages, stored } = &relay.numbers;
    let [messages, uploads, downloaded, refused, packages, stored] =
        [messages, uploads, downloaded, refused, packages, stored].map(|number| number.load(Relaxed));
    format!(
        "players {players}\nmessages {messages}\nuploads {uploads}\npackages {packages}\nstored_bytes {stored}\n\
         downloaded_bytes {downloaded}\nrefused {refused}\n"
    )
}

async fn download(
    State(relay): State<Arc<Relay>>,
    Address(address): Address,
    Path(hash): Path<String>,
    request: Request,
) -> Result<impl IntoResponse, Refusal> {
    let Some(path) = relay.storage.find(&hash) else {
        relay.limits.download(address, 0)?;
        return Err(relay.missing(&hash));
    };
    let is_head = request.method() == Method::HEAD;
    let answer = ServeFile::new(path).try_call(request).await?;
    // Garry's Mod asks for a file in pieces.
    let length = answer.headers().get(CONTENT_LENGTH).and_then(|length| length.to_str().ok()?.parse().ok()).unwrap_or(0);
    let length = if is_head { 0 } else { length };
    relay.limits.download(address, length)?;
    relay.numbers.downloaded.fetch_add(length, Relaxed);
    // No browser shows or runs what strangers uploaded.
    let headers = [
        (CONTENT_DISPOSITION, "attachment"),
        (CONTENT_SECURITY_POLICY, "default-src 'none'; sandbox"),
        (X_CONTENT_TYPE_OPTIONS, "nosniff"),
    ];
    Ok((headers, answer))
}

async fn upload(
    State(relay): State<Arc<Relay>>,
    Address(address): Address,
    Path(hash): Path<String>,
    headers: HeaderMap,
    body: Body,
) -> Result<StatusCode, Refusal> {
    let length = headers.get(CONTENT_LENGTH).and_then(|length| length.to_str().ok()?.parse().ok());
    let length = length.ok_or_else(|| Refusal::never(StatusCode::LENGTH_REQUIRED, "the upload does not say how long it is"))?;
    relay.limits.upload(address, length)?;
    if relay.storage.is_blocked(&hash) {
        return Err(relay.missing(&hash));
    }
    relay.limits.may_check(address)?;
    let file = blocking(relay.clone(), move |relay| relay.storage.reserve(length)).await?;
    let received = async {
        let upload = Storage::receive(file, &hash, body).await?;
        relay.check(address, &upload).await?;
        Ok(upload)
    };
    let late = |_| Refusal::later(StatusCode::REQUEST_TIMEOUT, "the upload took too long", MINUTE);
    let upload = timeout(TRANSFER_TIMEOUT, received)
        .await
        .map_err(late)?
        .inspect_err(|refusal| relay.limits.count_junk(address, refusal))?;
    blocking(relay.clone(), move |relay| relay.storage.keep(upload, &hash, owner(&headers))).await?;
    relay.numbers.uploads.fetch_add(1, Relaxed);
    Ok(StatusCode::CREATED)
}

/// Deletes a package for the player who stored it, unless somebody wears it.
async fn withdraw(
    State(relay): State<Arc<Relay>>,
    Address(address): Address,
    Path(hash): Path<String>,
    headers: HeaderMap,
) -> Result<StatusCode, Refusal> {
    relay.limits.download(address, 0)?;
    let is_owner = relay.storage.is_owner(&hash, &owner(&headers).unwrap_or_default());
    if !is_owner.ok_or_else(|| relay.missing(&hash))? {
        return Err(Refusal::never(StatusCode::FORBIDDEN, "somebody else stored this avatar"));
    }
    if relay.presence().worn().contains(&hash) {
        return Err(Refusal::never(StatusCode::CONFLICT, "somebody wears this avatar"));
    }
    relay.storage.delete(&hash)?;
    Ok(StatusCode::NO_CONTENT)
}

/// A hash of the secret that a request comes with.
fn owner(headers: &HeaderMap) -> Option<String> {
    let secret = headers.get(AUTHORIZATION)?.to_str().ok()?.strip_prefix("Bearer ")?;
    Some(blake3::hash(secret.as_bytes()).to_string())
}

async fn play(
    State(relay): State<Arc<Relay>>,
    Address(address): Address,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Result<Response, Refusal> {
    let connection = relay.limits.connect(address)?;
    if relay.presence().len() >= MAX_PLAYERS {
        return Err(Refusal::later(StatusCode::SERVICE_UNAVAILABLE, "the relay is full, try again later", 5 * MINUTE));
    }
    let owner = owner(&headers);
    // The usual buffer is 128 KB, and there is one for every player.
    let upgrade = upgrade.max_message_size(MAX_MESSAGE_BYTES).max_frame_size(MAX_MESSAGE_BYTES).read_buffer_size(4 << 10);
    Ok(upgrade.on_upgrade(async move |mut socket| {
        let _connection = connection;
        let Ok(Some(Ok(Message::Text(text)))) = timeout(IDLE_TIMEOUT, socket.recv()).await else { return };
        let Ok(FromPlayer::Join { player }) = serde_json::from_str(&text) else { return };
        let admitted = blocking(relay.clone(), move |relay| relay.admit(player, owner, address)).await;
        let (visit, news) = match admitted {
            Ok(admitted) => admitted,
            Err(code) => {
                let _ = socket.send(Message::Close(Some(CloseFrame { code, reason: Default::default() }))).await;
                return;
            }
        };
        let (to_player, from_player) = socket.split();
        let said_goodbye = tokio::select! {
            _ = tell(to_player, news, &relay.numbers) => false,
            said_goodbye = listen(from_player, &relay, visit, address) => said_goodbye,
        };
        relay.presence().leave(visit, !said_goodbye);
    }))
}

/// Sends a player the news about those they meet.
async fn tell(mut socket: impl Sink<Message> + Unpin, mut news: mpsc::Receiver<Message>, numbers: &Numbers) {
    // The first ping goes out at once and tells the player that they are in.
    let mut pings = interval(PING_INTERVAL);
    loop {
        let message = tokio::select! {
            _ = pings.tick() => Message::Ping(Bytes::new()),
            message = news.recv() => match message {
                Some(message) => message,
                None => return,
            },
        };
        if socket.send(message).await.is_err() {
            return;
        }
        numbers.messages.fetch_add(1, Relaxed);
    }
}

/// Passes on what a player says until they leave or fall silent. Returns whether they said goodbye.
async fn listen(
    mut socket: impl Stream<Item = Result<Message, axum::Error>> + Unpin,
    relay: &Relay,
    me: Visit,
    address: IpAddr,
) -> bool {
    let mut pace = Allowance::messages();
    while let Ok(Some(Ok(message))) = timeout(IDLE_TIMEOUT, socket.next()).await {
        let text = match message {
            Message::Text(text) => text,
            Message::Close(_) => return true,
            _ => Default::default(),
        };
        // Not reading any further slows the sender down, and nothing gets lost.
        while let Err(wait) = pace.take(1 + (text.len() / PART_BYTES) as u64) {
            sleep(wait).await;
        }
        let messages = match serde_json::from_str(&text) {
            Ok(FromPlayer::Watch { players }) => {
                let watched = players.iter().take(MAX_WATCHED).map(|player| key(player)).collect();
                relay.tell(|presence| presence.watch(me, watched))
            }
            _ if text.len() > MAX_NEWS_BYTES => 0,
            // An outfit that names a package nobody can download would only cost the others a request each.
            Ok(FromPlayer::Wear(outfit)) if outfit.package.as_ref().is_some_and(|hash| relay.storage.find(hash).is_none()) => {
                relay.tell(|presence| presence.miss(me))
            }
            Ok(FromPlayer::Wear(outfit)) => relay.tell(|presence| presence.wear(me, outfit)),
            Ok(FromPlayer::React { trigger, value }) => relay.tell(|presence| presence.react(me, trigger, value)),
            _ => 0,
        };
        while let Err(wait) = relay.limits.deliver(address, messages) {
            sleep(wait).await;
        }
    }
    false
}

/// Looks after everything that nobody waits for.
async fn tidy(relay: Arc<Relay>) {
    let (mut minutes, mut hours) = (interval(relay.settings.tidy_every), interval(60 * MINUTE));
    loop {
        let work: fn(&Relay) = tokio::select! {
            _ = minutes.tick() => Relay::look_after_outfits,
            _ = hours.tick() => Relay::forget_the_absent,
        };
        blocking(relay.clone(), work).await;
    }
}

async fn count_refusals(State(relay): State<Arc<Relay>>, answer: Response) -> Response {
    let status = answer.status();
    if status.is_server_error() || status == StatusCode::TOO_MANY_REQUESTS {
        relay.numbers.refused.fetch_add(1, Relaxed);
    }
    answer
}

/// Runs work that waits for the disk where it holds up nobody.
async fn blocking<T: Send + 'static>(relay: Arc<Relay>, work: impl FnOnce(&Relay) -> T + Send + 'static) -> T {
    spawn_blocking(move || work(&relay)).await.expect("the work does not panic")
}

impl Relay {
    fn presence(&self) -> MutexGuard<'_, Presence> {
        self.presence.lock().unwrap()
    }

    /// Passes something on and returns how many messages that took.
    fn tell(&self, news: impl FnOnce(&mut Presence)) -> u64 {
        let mut presence = self.presence();
        let before = presence.sent;
        news(&mut presence);
        presence.sent - before
    }

    /// Finds out whether the games can use an upload.
    async fn check(&self, address: IpAddr, upload: &std::path::Path) -> Result<(), Refusal> {
        let _turn = self.turns.acquire().await.expect("never closed");
        // Others of the same address may have used it up while this one waited.
        self.limits.may_check(address)?;
        let start = Instant::now();
        let verdict = check::in_own_process(&self.settings.program, upload).await;
        self.limits.count_check(address, start.elapsed());
        verdict?
            .map_err(|reason| Refusal::never(StatusCode::UNPROCESSABLE_ENTITY, format!("the package cannot be used: {reason}")))
    }

    /// Lets a player in, or returns the code to close the connection with. An id that belongs to somebody else gets the same one
    /// whether its owner is connected or not, because that is nobody's business.
    fn admit(&self, player: String, owner: Option<String>, address: IpAddr) -> Result<(Visit, mpsc::Receiver<Message>), u16> {
        if player.len() > MAX_ID_BYTES {
            return Err(close_code::POLICY);
        }
        let known = self.claims.owner(&player);
        if known.is_some() && known != owner {
            return Err(TAKEN);
        }
        let entered = self.presence().enter(player.clone(), owner.clone()).ok_or(TAKEN)?;
        // Past the limit, players still get in, but the relay does not remember them.
        if let Some(owner) = owner.filter(|_| known.is_some() || self.limits.may_claim(address)) {
            let _ = self.claims.keep(&player, &owner);
        }
        Ok(entered)
    }

    /// Marks what players wear as used, and takes blocked packages off them.
    fn look_after_outfits(&self) {
        let worn = self.presence().worn();
        for package in worn.iter().filter(|package| self.storage.find(package).is_none()) {
            self.presence().take_off(package);
        }
        if let Ok((packages, stored)) = self.storage.size() {
            self.numbers.packages.store(packages as u64, Relaxed);
            self.numbers.stored.store(stored, Relaxed);
        }
        self.limits.tidy();
    }

    fn forget_the_absent(&self) {
        // Trying again in an hour is all there is to do about a disk that fails.
        let _ = self.claims.tidy();
        let _ = self.storage.tidy();
    }

    fn missing(&self, hash: &str) -> Refusal {
        if self.storage.is_blocked(hash) {
            Refusal::never(StatusCode::UNAVAILABLE_FOR_LEGAL_REASONS, "the operator of this relay blocked this avatar")
        } else {
            Refusal::never(StatusCode::NOT_FOUND, "the relay does not have this avatar")
        }
    }
}
