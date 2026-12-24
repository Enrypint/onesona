//! What one address may use, and what the relay answers when that is not enough.
//!
//! Addresses stay in memory, until their allowance is whole again.

use std::collections::HashMap;
use std::io;
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::extract::{ConnectInfo, FromRequestParts};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::{IntoResponse, Response};

use crate::pace::{Allowance, Limit};

pub const MINUTE: Duration = Duration::from_secs(60);
const HOUR: Duration = Duration::from_secs(3600);

/// Room for players who share an address: a LAN party, a dormitory or a provider that is short of addresses.
const CONNECTIONS: usize = 64;
const JOINS: Limit = Limit { amount: 200, per: Duration::from_secs(600) };
const NEW_NAMES: Limit = Limit { amount: 40, per: Duration::from_secs(24 * 3600) };
const UPLOADS: Limit = Limit { amount: 60, per: HOUR };
/// Something that is not an avatar counts as this many more. Checking uploads is the hardest work strangers can give the relay.
const JUNK: u64 = 5;
const UPLOAD_BYTES: Limit = Limit { amount: 512 << 20, per: HOUR };
/// A hundred large avatars, for someone who enters a full server for the first time.
const DOWNLOAD_BYTES: Limit = Limit { amount: 4 << 30, per: HOUR };
/// A request costs at least this much, so that tiny ones are limited too.
const SMALLEST_DOWNLOAD: u64 = 64 << 10;

pub struct Limits {
    /// Every connection holds a clone of its address's counter.
    connections: Mutex<HashMap<IpAddr, Arc<()>>>,
    joins: PerAddress,
    new_names: PerAddress,
    uploads: PerAddress,
    upload_bytes: PerAddress,
    download_bytes: PerAddress,
}

struct PerAddress {
    limit: Limit,
    spent: Mutex<HashMap<IpAddr, Allowance>>,
}

/// Whom a request counts against.
pub struct Address(pub IpAddr);

pub struct Refusal {
    status: StatusCode,
    reason: String,
    /// When it makes sense to ask again.
    wait: Option<Duration>,
}

impl Limits {
    pub fn new() -> Self {
        let [joins, new_names, uploads, upload_bytes, download_bytes] =
            [JOINS, NEW_NAMES, UPLOADS, UPLOAD_BYTES, DOWNLOAD_BYTES].map(|limit| PerAddress { limit, spent: Mutex::default() });
        Self { connections: Mutex::default(), joins, new_names, uploads, upload_bytes, download_bytes }
    }

    /// The connection counts for as long as the result lives.
    pub fn connect(&self, address: IpAddr) -> Result<Arc<()>, Refusal> {
        self.joins.take(address, 1)?;
        let mut connections = self.connections.lock().unwrap();
        let counter = connections.entry(address).or_default();
        if Arc::strong_count(counter) > CONNECTIONS {
            return Err(Refusal::later(StatusCode::TOO_MANY_REQUESTS, "too many players at this address", MINUTE));
        }
        Ok(counter.clone())
    }

    pub fn may_claim(&self, address: IpAddr) -> bool {
        self.new_names.take(address, 1).is_ok()
    }

    pub fn upload(&self, address: IpAddr, bytes: u64) -> Result<(), Refusal> {
        self.uploads.take(address, 1)?;
        self.upload_bytes.take(address, bytes)
    }

    pub fn count_junk(&self, address: IpAddr, refusal: &Refusal) {
        if refusal.wait.is_none() {
            let _ = self.uploads.take(address, JUNK);
        }
    }

    pub fn download(&self, address: IpAddr, bytes: u64) -> Result<(), Refusal> {
        self.download_bytes.take(address, bytes.max(SMALLEST_DOWNLOAD))
    }

    /// Forgets addresses that have their whole allowance.
    pub fn tidy(&self) {
        self.connections.lock().unwrap().retain(|_, counter| Arc::strong_count(counter) > 1);
        for table in [&self.joins, &self.new_names, &self.uploads, &self.upload_bytes, &self.download_bytes] {
            table.spent.lock().unwrap().retain(|_, allowance| allowance.rested > Instant::now());
        }
    }
}

impl PerAddress {
    fn take(&self, address: IpAddr, amount: u64) -> Result<(), Refusal> {
        let mut spent = self.spent.lock().unwrap();
        let allowance = spent.entry(address).or_insert_with(|| Allowance::new(self.limit));
        allowance.take(amount).map_err(|wait| {
            let minutes = wait.as_secs() / 60 + 1;
            let reason = format!("this address has used up its share of the relay, try again in {minutes} min");
            Refusal::later(StatusCode::TOO_MANY_REQUESTS, reason, wait)
        })
    }
}

impl<S: Sync> FromRequestParts<S> for Address {
    type Rejection = StatusCode;

    /// A peer on a private network is the reverse proxy, which appends the real address.
    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, StatusCode> {
        let ConnectInfo(peer) = parts.extensions.get::<ConnectInfo<SocketAddr>>().ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;
        let is_proxy = match peer.ip().to_canonical() {
            IpAddr::V4(peer) => peer.is_loopback() || peer.is_private(),
            IpAddr::V6(peer) => peer.is_loopback() || peer.is_unique_local(),
        };
        let forwarded = || {
            let header = parts.headers.get_all("x-forwarded-for").iter().next_back()?;
            header.to_str().ok()?.rsplit(',').next()?.trim().parse().ok()
        };
        Ok(Self(match is_proxy.then(forwarded).flatten().unwrap_or(peer.ip()).to_canonical() {
            // A provider gives every customer at least a whole /64.
            IpAddr::V6(address) => Ipv6Addr::from_bits(address.to_bits() & (!0 << 64)).into(),
            address => address,
        }))
    }
}

impl Refusal {
    pub fn never(status: StatusCode, reason: impl Into<String>) -> Self {
        Self { status, reason: reason.into(), wait: None }
    }

    pub fn later(status: StatusCode, reason: impl Into<String>, wait: Duration) -> Self {
        Self { status, reason: reason.into(), wait: Some(wait) }
    }
}

impl From<io::Error> for Refusal {
    fn from(_: io::Error) -> Self {
        Self::later(StatusCode::INTERNAL_SERVER_ERROR, "the relay has a problem with its disk", MINUTE)
    }
}

impl IntoResponse for Refusal {
    fn into_response(self) -> Response {
        let wait = self.wait.map(|wait| [("retry-after", (wait.as_secs() + 1).to_string())]);
        (self.status, wait, self.reason).into_response()
    }
}
