use std::{
    collections::HashMap,
    sync::{Mutex, PoisonError},
};

use s1post_auth::DigestMemory;

/// Digest nonces received during the run, so later requests can sign without sending twice.
///
/// Kept per place that declares the auth, and per server: signing another server's requests with this
/// nonce would hand it a hash of the password.
#[derive(Default)]
pub(crate) struct Logins(Mutex<HashMap<(String, String), DigestMemory>>);

impl Logins {
    pub fn at(&self, owner: &str, origin: String) -> DigestMemory {
        let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        known.entry((owner.to_owned(), origin)).or_default().clone()
    }
}
