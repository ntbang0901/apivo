//! Who has been heard from lately. Kept in memory only: after a restart everyone shows as away
//! until their app calls again.

use std::{
    collections::HashMap,
    sync::{Mutex, PoisonError},
};

/// A waiting app asks again at least every 25 seconds.
const AWAY_AFTER: i64 = 45 * 1000;

#[derive(Default)]
pub struct Presence(Mutex<HashMap<String, i64>>);

impl Presence {
    pub fn heard(&self, account: &str, now: i64) {
        let mut heard = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        heard.insert(account.to_owned(), now);
    }

    pub fn is_online(&self, account: &str, now: i64) -> bool {
        let heard = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        heard.get(account).is_some_and(|at| now - at < AWAY_AFTER)
    }
}
