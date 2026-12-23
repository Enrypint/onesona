//! The relay: it tells players about those they watch and keeps the packages they wear.
//!
//! It never writes player ids or addresses anywhere.

use std::collections::HashMap;
use std::io;
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::ws::{Message, Utf8Bytes, WebSocketUpgrade};
use axum::extract::{ConnectInfo, Path, Request, State};
use axum::http::{HeaderMap, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::serve::ListenerExt;
use futures_util::{Sink, SinkExt, Stream, StreamExt};
use sona::protocol::{FromPlayer, FromRelay};
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio::time::{interval, sleep, timeout};
use tower_http::cors::{Any, CorsLayer};
use tower_http::services::ServeFile;

use crate::pace::Pace;
use crate::packages::Packages;
use crate::presence::{Key, Presence, key};
use crate::{IDLE_TIMEOUT, MAX_MESSAGE_BYTES, MAX_WATCHED, TRANSFER_TIMEOUT};

/// Room for players who share an address, for example at a LAN party.
const CONNECTIONS_PER_ADDRESS: usize = 32;
/// An address may upload this many packages at once, then one per [`UPLOAD_INTERVAL`].
const UPLOAD_BURST: u32 = 20;
const UPLOAD_INTERVAL: Duration = Duration::from_secs(60);
const PING_INTERVAL: Duration = Duration::from_secs(3);

struct Relay {
    presence: Mutex<Presence>,
    /// Every connection holds a clone of its address's counter.
    connections: Mutex<HashMap<IpAddr, Arc<()>>>,
    uploads: Mutex<HashMap<IpAddr, Pace>>,
    packages: Packages,
}

/// Runs the relay. `budget` is how many bytes of packages the folder may hold.
pub async fn serve(listener: TcpListener, folder: PathBuf, budget: u64) -> io::Result<()> {
    let relay = Relay {
        presence: Mutex::default(),
        connections: Mutex::default(),
        uploads: Mutex::default(),
        packages: Packages::open(folder, budget)?,
    };
    let app = Router::new()
        .route("/play", get(play))
        .route("/packages/{hash}", get(download).put(upload))
        .layer(CorsLayer::new().allow_origin(Any).allow_methods(Method::GET))
        .with_state(Arc::new(relay))
        .into_make_service_with_connect_info::<SocketAddr>();
    let listener = listener.tap_io(|stream| {
        let _ = stream.set_nodelay(true);
    });
    axum::serve(listener, app).await
}

async fn download(
    State(relay): State<Arc<Relay>>,
    Path(hash): Path<String>,
    request: Request,
) -> Result<impl IntoResponse, StatusCode> {
    let path = relay.packages.find(&hash).ok_or(StatusCode::NOT_FOUND)?;
    ServeFile::new(path).try_call(request).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn upload(
    State(relay): State<Arc<Relay>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(hash): Path<String>,
    body: Body,
) -> Result<StatusCode, StatusCode> {
    if !relay.may_upload(address(peer.ip(), &headers)) {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }
    timeout(TRANSFER_TIMEOUT, relay.packages.receive(&hash, body)).await.map_err(|_| StatusCode::REQUEST_TIMEOUT)??;
    Ok(StatusCode::CREATED)
}

async fn play(
    State(relay): State<Arc<Relay>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Response {
    let Some(connection) = relay.count_connection(address(peer.ip(), &headers)) else {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    };
    upgrade.max_message_size(MAX_MESSAGE_BYTES).on_upgrade(async move |mut socket| {
        let _connection = connection;
        let Ok(Some(Ok(Message::Text(text)))) = timeout(IDLE_TIMEOUT, socket.recv()).await else { return };
        let Ok(FromPlayer::Join { player }) = serde_json::from_str(&text) else { return };
        let me = key(&player);
        let Some(news) = relay.presence().enter(me) else { return };
        let (to_player, from_player) = socket.split();
        tokio::select! {
            _ = tell(to_player, news) => {}
            _ = listen(from_player, &relay, me, &player) => {}
        }
        relay.presence().leave(me, json(&FromRelay::Left { player }));
    })
}

/// Sends a player the news about those they watch.
async fn tell(mut socket: impl Sink<Message> + Unpin, mut news: mpsc::Receiver<Utf8Bytes>) {
    // The first ping goes out at once and tells the player that they are in.
    let mut pings = interval(PING_INTERVAL);
    loop {
        let message = tokio::select! {
            _ = pings.tick() => Message::Ping(Bytes::new()),
            text = news.recv() => match text {
                Some(text) => Message::Text(text),
                None => return,
            },
        };
        if socket.send(message).await.is_err() {
            return;
        }
    }
}

/// Passes on what a player says until they leave or fall silent.
async fn listen(mut socket: impl Stream<Item = Result<Message, axum::Error>> + Unpin, relay: &Relay, me: Key, player: &str) {
    let mut pace = Pace::messages();
    while let Ok(Some(Ok(message))) = timeout(IDLE_TIMEOUT, socket.next()).await {
        // Not reading any further slows the sender down, and nothing gets lost.
        while !pace.step() {
            sleep(Duration::from_millis(10)).await;
        }
        let Message::Text(text) = message else { continue };
        let player = player.to_owned();
        match serde_json::from_str(&text) {
            Ok(FromPlayer::Wear(outfit)) => relay.presence().wear(me, json(&FromRelay::Wears { player, outfit })),
            Ok(FromPlayer::React { trigger, value }) => {
                relay.presence().announce(me, json(&FromRelay::Reacts { player, trigger, value }));
            }
            Ok(FromPlayer::Watch { players }) => {
                relay.presence().watch(me, players.iter().take(MAX_WATCHED).map(|player| key(player)).collect());
            }
            Ok(FromPlayer::Join { .. }) | Err(_) => {}
        }
    }
}

fn json(message: &FromRelay) -> Utf8Bytes {
    serde_json::to_string(message).expect("messages are plain data").into()
}

impl Relay {
    fn presence(&self) -> MutexGuard<'_, Presence> {
        self.presence.lock().unwrap()
    }

    /// The connection counts for as long as the result lives.
    fn count_connection(&self, address: IpAddr) -> Option<Arc<()>> {
        let mut connections = self.connections.lock().unwrap();
        connections.retain(|_, counter| Arc::strong_count(counter) > 1);
        let counter = connections.entry(address).or_default();
        (Arc::strong_count(counter) <= CONNECTIONS_PER_ADDRESS).then(|| counter.clone())
    }

    fn may_upload(&self, address: IpAddr) -> bool {
        let mut uploads = self.uploads.lock().unwrap();
        uploads.retain(|_, pace| pace.rested > Instant::now());
        uploads.entry(address).or_insert_with(|| Pace::new(UPLOAD_INTERVAL, UPLOAD_BURST)).step()
    }
}

/// Whom a request counts against. A peer on a private network is the reverse proxy, which appends the real address.
fn address(peer: IpAddr, headers: &HeaderMap) -> IpAddr {
    let is_proxy = match peer.to_canonical() {
        IpAddr::V4(peer) => peer.is_loopback() || peer.is_private(),
        IpAddr::V6(peer) => peer.is_loopback() || peer.is_unique_local(),
    };
    let forwarded =
        || headers.get_all("x-forwarded-for").iter().next_back()?.to_str().ok()?.rsplit(',').next()?.trim().parse().ok();
    match is_proxy.then(forwarded).flatten().unwrap_or(peer).to_canonical() {
        // A provider gives every customer at least a whole /64.
        IpAddr::V6(address) => Ipv6Addr::from_bits(address.to_bits() & (!0 << 64)).into(),
        address => address,
    }
}
