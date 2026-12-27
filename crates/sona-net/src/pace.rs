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
        let wait = self.wait(amount);
        if !wait.is_zero() {
            return Err(wait);
        }
        self.spend(amount);
        Ok(())
    }

    /// How long to wait until a part of the allowance is there.
    pub fn wait(&self, amount: u64) -> Duration {
        let now = Instant::now();
        (self.rested.max(now) + self.share(amount)).saturating_duration_since(now + self.limit.per)
    }

    /// Takes a part of the allowance even if it is not there.
    pub fn spend(&mut self, amount: u64) {
        self.rested = self.rested.max(Instant::now()) + self.share(amount);
    }

    fn share(&self, amount: u64) -> Duration {
        self.limit.per.mul_f64(amount as f64 / self.limit.amount as f64)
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
    /// Longest pause while nobody answers. Then it is the player's own line that is away, and everything should be back with it.
    const UNANSWERED: Duration = Duration::from_secs(15);

    /// The next pause, which is at least as long as the relay asked for in its answer.
    pub fn next(&mut self, answer: Option<Duration>) -> Duration {
        let pause = if answer.is_some() { self.0 } else { self.0.min(Self::UNANSWERED) };
        self.0 = (pause * 2).min(Self::LONGEST);
        let random = RandomState::new().hash_one(()) as f64 / u64::MAX as f64;
        pause.mul_f64(0.5 + random).max(answer.unwrap_or_default().min(Self::LIMIT))
    }
}

impl Default for Patience {
    fn default() -> Self {
        Self(Self::SHORTEST)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pauses_grow_but_not_while_nobody_answers() {
        let mut patience = Patience::default();
        assert!((0..20).all(|_| patience.next(None) < Duration::from_secs(23)));
        (0..10).for_each(|_| _ = patience.next(Some(Duration::ZERO)));
        assert!(patience.next(Some(Duration::ZERO)) >= Patience::LONGEST / 2);
        assert_eq!(patience.next(Some(Duration::from_secs(7200))), Patience::LIMIT);
    }
}
