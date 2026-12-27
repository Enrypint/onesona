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

/// A customer can have a whole /48 of the long addresses. All of it together may use this many times as much as one address.
const NETWORK: u64 = 8;

/// Room for players who share an address: a LAN party, a dormitory or a provider that is short of addresses.
const CONNECTIONS: u64 = 64;
const JOINS: Limit = Limit { amount: 200, per: Duration::from_secs(600) };
/// One message reaches everyone who meets the player. This is what 64 players in a crowd of 256 need when a lot happens.
const DELIVERIES: Limit = Limit { amount: 60_000, per: Duration::from_secs(10) };
const DAY: Duration = Duration::from_secs(24 * 3600);
const NEW_NAMES: Limit = Limit { amount: 40, per: DAY };
/// From all addresses together, because each takes a file.
const ALL_NEW_NAMES: Limit = Limit { amount: 100_000, per: DAY };
const UPLOADS: Limit = Limit { amount: 60, per: HOUR };
/// Something that is not an avatar counts as this many more. Checking uploads is the hardest work strangers can give the relay.
const JUNK: u64 = 5;
/// Milliseconds that checking uploads may take. A usual avatar needs a few hundred.
const CHECKS: Limit = Limit { amount: 300_000, per: HOUR };
const UPLOAD_BYTES: Limit = Limit { amount: 512 << 20, per: HOUR };
/// A hundred large avatars, for someone who enters a full server for the first time.
const DOWNLOAD_BYTES: Limit = Limit { amount: 4 << 30, per: HOUR };
/// A request costs at least this much, so that tiny ones are limited too.
const SMALLEST_DOWNLOAD: u64 = 64 << 10;

pub struct Limits {
    /// Every connection holds clones of the counters of its [`sources`].
    connections: Mutex<HashMap<Source, Arc<()>>>,
    joins: PerAddress,
    deliveries: PerAddress,
    new_names: PerAddress,
    all_new_names: Mutex<Allowance>,
    uploads: PerAddress,
    checks: PerAddress,
    upload_bytes: PerAddress,
    download_bytes: PerAddress,
}

struct PerAddress {
    limit: Limit,
    spent: Mutex<HashMap<Source, Allowance>>,
}

/// An address or a network, and how many times the limit it may use.
type Source = (IpAddr, u64);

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
        let [joins, deliveries, new_names, uploads, checks, upload_bytes, download_bytes] =
            [JOINS, DELIVERIES, NEW_NAMES, UPLOADS, CHECKS, UPLOAD_BYTES, DOWNLOAD_BYTES]
                .map(|limit| PerAddress { limit, spent: Mutex::default() });
        let (connections, all_new_names) = (Mutex::default(), Mutex::new(Allowance::new(ALL_NEW_NAMES)));
        Self { connections, joins, deliveries, new_names, all_new_names, uploads, checks, upload_bytes, download_bytes }
    }

    /// The connection counts for as long as the result lives.
    pub fn connect(&self, address: IpAddr) -> Result<Vec<Arc<()>>, Refusal> {
        self.joins.take(address, 1)?;
        let mut connections = self.connections.lock().unwrap();
        let counters = sources(address).map(|source| {
            let counter = connections.entry(source).or_default();
            if Arc::strong_count(counter) as u64 > CONNECTIONS * source.1 {
                return Err(Refusal::later(StatusCode::TOO_MANY_REQUESTS, "too many players at this address", MINUTE));
            }
            Ok(counter.clone())
        });
        counters.collect()
    }

    /// Counts messages to others that a player caused. Fails with how long to wait before counting them again.
    pub fn deliver(&self, address: IpAddr, messages: u64) -> Result<(), Duration> {
        self.deliveries.take(address, messages)
    }

    pub fn may_claim(&self, address: IpAddr) -> bool {
        self.new_names.take(address, 1).is_ok() && self.all_new_names.lock().unwrap().take(1).is_ok()
    }

    pub fn upload(&self, address: IpAddr, bytes: u64) -> Result<(), Refusal> {
        self.uploads.take(address, 1)?;
        Ok(self.upload_bytes.take(address, bytes)?)
    }

    pub fn may_check(&self, address: IpAddr) -> Result<(), Refusal> {
        Ok(self.checks.take(address, 1)?)
    }

    /// Counts how long a check took, which nobody knows before.
    pub fn count_check(&self, address: IpAddr, time: Duration) {
        self.checks.spend(address, time.as_millis() as u64);
    }

    pub fn count_junk(&self, address: IpAddr, refusal: &Refusal) {
        if refusal.wait.is_none() {
            self.uploads.spend(address, JUNK);
        }
    }

    pub fn download(&self, address: IpAddr, bytes: u64) -> Result<(), Refusal> {
        Ok(self.download_bytes.take(address, bytes.max(SMALLEST_DOWNLOAD))?)
    }

    /// Forgets addresses that have their whole allowance.
    pub fn tidy(&self) {
        self.connections.lock().unwrap().retain(|_, counter| Arc::strong_count(counter) > 1);
        let Self { joins, deliveries, new_names, uploads, checks, upload_bytes, download_bytes, .. } = self;
        for table in [joins, deliveries, new_names, uploads, checks, upload_bytes, download_bytes] {
            table.spent.lock().unwrap().retain(|_, allowance| allowance.rested > Instant::now());
        }
    }
}

impl PerAddress {
    /// Fails with how long to wait, and takes nothing then.
    fn take(&self, address: IpAddr, amount: u64) -> Result<(), Duration> {
        let mut spent = self.spent.lock().unwrap();
        let wait = sources(address).map(|source| self.allowance(&mut spent, source).wait(amount)).max();
        if let Some(wait) = wait.filter(|wait| !wait.is_zero()) {
            return Err(wait);
        }
        sources(address).for_each(|source| self.allowance(&mut spent, source).spend(amount));
        Ok(())
    }

    fn spend(&self, address: IpAddr, amount: u64) {
        let mut spent = self.spent.lock().unwrap();
        sources(address).for_each(|source| self.allowance(&mut spent, source).spend(amount));
    }

    fn allowance<'a>(&self, spent: &'a mut HashMap<Source, Allowance>, source: Source) -> &'a mut Allowance {
        let limit = Limit { amount: self.limit.amount * source.1, ..self.limit };
        spent.entry(source).or_insert_with(|| Allowance::new(limit))
    }
}

/// Everything that a request from an address counts against: the address, and for a long one its network.
fn sources(address: IpAddr) -> impl Iterator<Item = Source> {
    let network = match address {
        IpAddr::V6(address) => Some((Ipv6Addr::from_bits(address.to_bits() & (!0 << 80)).into(), NETWORK)),
        IpAddr::V4(_) => None,
    };
    [(address, 1)].into_iter().chain(network)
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

/// An address has to wait this long for its next share.
impl From<Duration> for Refusal {
    fn from(wait: Duration) -> Self {
        let minutes = wait.as_secs() / 60 + 1;
        let reason = format!("this address has used up its share of the relay, try again in {minutes} min");
        Self::later(StatusCode::TOO_MANY_REQUESTS, reason, wait)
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
