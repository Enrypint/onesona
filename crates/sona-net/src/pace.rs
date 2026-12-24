//! How often something may happen, and how long to wait after it did not work.

use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::time::{Duration, Instant};

/// So much of something in a period, all at once if need be.
#[derive(Clone, Copy)]
pub struct Limit {
    pub amount: u64,
    pub per: Duration,
}

pub struct Allowance {
    limit: Limit,
    /// When all of it is available again.
    pub rested: Instant,
}

impl Allowance {
    pub fn new(limit: Limit) -> Self {
        Self { limit, rested: Instant::now() }
    }

    /// The pace the relay demands of a player's messages. Clients keep it, so that nothing they send has to wait.
    pub fn messages() -> Self {
        Self::new(Limit { amount: 40, per: Duration::from_secs(2) })
    }

    /// Takes a part of the allowance, or says how long to wait until that is possible.
    pub fn take(&mut self, amount: u64) -> Result<(), Duration> {
        let now = Instant::now();
        let rested = self.rested.max(now) + self.limit.per.mul_f64(amount as f64 / self.limit.amount as f64);
        let wait = rested.saturating_duration_since(now + self.limit.per);
        if !wait.is_zero() {
            return Err(wait);
        }
        self.rested = rested;
        Ok(())
    }
}

/// Pauses between attempts. They grow, so that a relay that is away stays unnoticed, and they are random, so that players
/// do not all return in the same second.
pub struct Patience(Duration);

impl Patience {
    const SHORTEST: Duration = Duration::from_secs(1);
    pub const LONGEST: Duration = Duration::from_secs(300);
    /// The relay may ask for more, but no longer than this.
    const LIMIT: Duration = Duration::from_secs(3600);

    /// The next pause, which is at least as long as the relay asked for.
    pub fn next(&mut self, asked: Duration) -> Duration {
        let pause = self.0;
        self.0 = (pause * 2).min(Self::LONGEST);
        let random = RandomState::new().hash_one(()) as f64 / u64::MAX as f64;
        pause.mul_f64(0.5 + random).max(asked.min(Self::LIMIT))
    }
}

impl Default for Patience {
    fn default() -> Self {
        Self(Self::SHORTEST)
    }
}
