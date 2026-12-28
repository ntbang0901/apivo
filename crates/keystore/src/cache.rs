//! A document fetched from a store, and when it becomes too old.

use std::time::{Duration, Instant};

use serde_json::Value;

use crate::now;

/// A dynamic secret creates a new account on every read, so the user name and password of one
/// request have to come from the same document, even when the user asked for no caching.
const PAIRED: Duration = Duration::from_secs(5);

/// A document fetched from a store.
pub(crate) struct Fetched {
    pub value: Value,
    /// The store only allows it to be kept this long.
    pub lease: Option<Duration>,
    /// Every read creates a different set.
    pub dynamic: bool,
    /// Changes all the time and must not be kept.
    pub volatile: bool,
}

impl Fetched {
    pub fn plain(value: Value) -> Self {
        Self {
            value,
            lease: None,
            dynamic: false,
            volatile: false,
        }
    }
}

pub(crate) struct Held {
    pub value: Value,
    at: Instant,
    /// The wall clock keeps going while the machine sleeps; `Instant` does not.
    wall: i64,
    lease: Option<Duration>,
    dynamic: bool,
}

impl Held {
    pub fn of(fetched: &Fetched) -> Self {
        Self {
            value: fetched.value.clone(),
            at: Instant::now(),
            wall: now(),
            lease: fetched.lease,
            dynamic: fetched.dynamic,
        }
    }

    pub fn age(&self) -> Duration {
        let wall = u64::try_from(now() - self.wall).unwrap_or_default();
        self.at.elapsed().max(Duration::from_millis(wall))
    }

    pub fn is_fresh(&self, max_age: Duration) -> bool {
        let mut limit = match self.dynamic {
            true => max_age.max(PAIRED),
            false => max_age,
        };
        if let Some(lease) = self.lease {
            limit = limit.min(lease.mul_f64(0.9));
        }
        self.age() < limit
    }
}
