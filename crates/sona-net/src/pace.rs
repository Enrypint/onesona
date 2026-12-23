//! Limits how often something may happen, while leaving room for bursts.

use std::time::{Duration, Instant};

pub struct Pace {
    every: Duration,
    burst: u32,
    /// When the whole burst is available again.
    pub rested: Instant,
}

impl Pace {
    /// `burst` steps at once, then one per `every`.
    pub fn new(every: Duration, burst: u32) -> Self {
        Self { every, burst, rested: Instant::now() }
    }

    /// The pace the relay demands of a player's messages. Clients keep it, so that nothing they send has to wait.
    pub fn messages() -> Self {
        Self::new(Duration::from_millis(50), 40)
    }

    /// Takes a step if it is allowed now.
    pub fn step(&mut self) -> bool {
        let now = Instant::now();
        let rested = self.rested.max(now) + self.every;
        let allowed = rested <= now + self.every * self.burst;
        if allowed {
            self.rested = rested;
        }
        allowed
    }
}
