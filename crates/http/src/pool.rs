//! The pool of idle connections, and the pinned connections for NTLM.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant, SystemTime},
};

use s1post_core::Connection;
use tokio::sync::{Mutex as AsyncMutex, OwnedMutexGuard};

use crate::{h1::H1, h2::H2, proxy::Proxy, tls::TlsKey};

#[cfg(test)]
mod tests;

/// Beyond this, routers and firewalls tend to forget the connection silently.
const IDLE: Duration = Duration::from_secs(60);
/// Across all servers. An app opened from Finder only gets 256 files and connections at once.
const MAX_IDLE: usize = 64;

/// Two requests can share a connection when every field here is the same.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) struct Key {
    /// Who receives the request. `None` when a proxy forwards: one proxy connection serves every server.
    pub origin: Option<(String, u16)>,
    pub proxy: Option<Proxy>,
    pub tls: Option<TlsKey>,
    /// HTTP/2 sent directly without TLS.
    pub cleartext_h2: bool,
}

pub(crate) enum Wire {
    H1(H1),
    H2(H2),
}

/// A connection taken out for one exchange.
pub(crate) struct Lease {
    pub wire: Wire,
    pub info: Connection,
}

/// A timestamp that stays right after the machine sleeps: on macOS `Instant` stands still during sleep,
/// while the router forgot the connection long ago.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Moment {
    awake: Instant,
    wall: SystemTime,
}

impl Moment {
    fn now() -> Self {
        Self {
            awake: Instant::now(),
            wall: SystemTime::now(),
        }
    }

    fn elapsed(&self) -> Duration {
        let wall = self.wall.elapsed().unwrap_or_default();
        self.awake.elapsed().max(wall)
    }
}

struct Idle {
    conn: H1,
    info: Connection,
    since: Moment,
    keep: Duration,
}

#[derive(Default)]
struct Slot {
    idle: Vec<Idle>,
    h2: Option<(H2, Connection, Moment)>,
    opening: Arc<AsyncMutex<()>>,
    /// The last connect did not end up on HTTP/2, so there is no need to queue for sharing anymore.
    parallel: bool,
}

impl Slot {
    fn idle_since(&self) -> impl Iterator<Item = Moment> {
        let h2 = self.h2.iter().filter(|(h2, ..)| !h2.is_shared());
        let h2 = h2.map(|(_, _, used)| *used);
        self.idle.iter().map(|idle| idle.since).chain(h2)
    }
}

#[derive(Default)]
pub(crate) struct Pool {
    slots: Mutex<HashMap<Key, Slot>>,
    pins: Mutex<HashMap<u64, Arc<AsyncMutex<Pinned>>>>,
}

/// Connections of one pin number. A redirect to another server gets its own connection there.
#[derive(Default)]
pub(crate) struct Pinned(HashMap<Key, (Lease, Moment)>);

impl Pool {
    pub fn take(&self, key: &Key, skip_idle: bool) -> Option<Lease> {
        let mut slots = lock(&self.slots);
        prune(&mut slots);
        let slot = slots.get_mut(key)?;
        if let Some((h2, info, used)) = &mut slot.h2 {
            if h2.is_alive() {
                *used = Moment::now();
                return Some(Lease {
                    wire: Wire::H2(h2.clone()),
                    info: reused(info),
                });
            }
            slot.h2 = None;
        }
        while let Some(mut idle) = slot.idle.pop() {
            if !skip_idle && idle.conn.is_idle() {
                return Some(Lease {
                    wire: Wire::H1(idle.conn),
                    info: reused(&idle.info),
                });
            }
        }
        None
    }

    pub fn put(&self, key: &Key, conn: H1, info: Connection, keep: Option<Duration>) {
        let mut slots = lock(&self.slots);
        let slot = slots.entry(key.clone()).or_default();
        slot.idle.push(Idle {
            conn,
            info,
            since: Moment::now(),
            keep: keep.unwrap_or(IDLE).min(IDLE),
        });
        drop_excess(&mut slots);
    }

    pub fn share(&self, key: &Key, h2: &H2, info: &Connection) {
        let mut slots = lock(&self.slots);
        let slot = slots.entry(key.clone()).or_default();
        slot.parallel = false;
        slot.h2 = Some((h2.clone(), info.clone(), Moment::now()));
        drop_excess(&mut slots);
    }

    /// Drops the broken HTTP/2 connection, unless someone already replaced it with a new one.
    pub fn forget(&self, key: &Key, h2: &H2) {
        if let Some(slot) = lock(&self.slots).get_mut(key)
            && slot
                .h2
                .as_ref()
                .is_some_and(|(current, ..)| current.is_same(h2))
        {
            slot.h2 = None;
        }
    }

    /// The first requests to one HTTPS server take turns opening a connection: if it turns out to be
    /// HTTP/2, the later ones share it. `None` means there is no need to wait.
    pub async fn queue(&self, key: &Key) -> Option<OwnedMutexGuard<()>> {
        let opening = {
            let mut slots = lock(&self.slots);
            let slot = slots.entry(key.clone()).or_default();
            if slot.parallel {
                return None;
            }
            slot.opening.clone()
        };
        let turn = opening.lock_owned().await;
        let parallel = lock(&self.slots).get(key).is_some_and(|slot| slot.parallel);
        (!parallel).then_some(turn)
    }

    /// Not HTTP/2, or the connect failed: those waiting just open their own connections at once.
    pub fn go_parallel(&self, key: &Key) {
        lock(&self.slots).entry(key.clone()).or_default().parallel = true;
    }

    /// Holds the place of a pin number. The next send with the same number waits for the previous one.
    pub async fn pin(&self, number: u64) -> OwnedMutexGuard<Pinned> {
        let pinned = {
            let mut pins = lock(&self.pins);
            drop_old_pins(&mut pins);
            pins.entry(number).or_default().clone()
        };
        pinned.lock_owned().await
    }
}

impl Pinned {
    pub fn take(&mut self, key: &Key) -> Option<Lease> {
        let (mut lease, _) = self.0.remove(key)?;
        let alive = match &mut lease.wire {
            Wire::H1(conn) => conn.is_idle(),
            Wire::H2(h2) => h2.is_alive(),
        };
        lease.info.reused = true;
        alive.then_some(lease)
    }

    pub fn put(&mut self, key: &Key, lease: Lease) {
        self.0.insert(key.clone(), (lease, Moment::now()));
    }

    /// Last use, `None` when no connection is left.
    fn last_used(&self) -> Option<Moment> {
        self.0.values().map(|(_, used)| *used).max()
    }
}

/// Drops pin numbers unused for a long time, and the oldest ones when there are too many. Numbers in use stay.
fn drop_old_pins(pins: &mut HashMap<u64, Arc<AsyncMutex<Pinned>>>) {
    let mut idle: Vec<(Moment, u64)> = vec![];
    pins.retain(|number, pinned| {
        if Arc::strong_count(pinned) > 1 {
            return true;
        }
        let used = pinned.try_lock().ok().and_then(|p| p.last_used());
        let used = used.filter(|used| used.elapsed() < IDLE);
        idle.extend(used.map(|used| (used, *number)));
        used.is_some()
    });
    idle.sort_unstable();
    for (_, number) in idle.iter().take(idle.len().saturating_sub(MAX_IDLE)) {
        pins.remove(number);
    }
}

fn reused(info: &Connection) -> Connection {
    Connection {
        reused: true,
        ..info.clone()
    }
}

fn prune(slots: &mut HashMap<Key, Slot>) {
    slots.retain(|_, slot| {
        slot.idle.retain(|idle| idle.since.elapsed() < idle.keep);
        if let Some((h2, _, used)) = &slot.h2
            && !h2.is_shared()
            && used.elapsed() > IDLE
        {
            slot.h2 = None;
        }
        !slot.idle.is_empty()
            || slot.h2.is_some()
            || Arc::strong_count(&slot.opening) > 1
            || slot.parallel
    });
}

/// Drops the connections idle the longest, across all servers.
fn drop_excess(slots: &mut HashMap<Key, Slot>) {
    let mut idle: Vec<Moment> = slots.values().flat_map(Slot::idle_since).collect();
    if idle.len() <= MAX_IDLE {
        return;
    }
    idle.sort_unstable();
    let newest_dropped = idle[idle.len() - MAX_IDLE - 1];
    for slot in slots.values_mut() {
        slot.idle.retain(|idle| idle.since > newest_dropped);
        if let Some((h2, _, used)) = &slot.h2
            && !h2.is_shared()
            && *used <= newest_dropped
        {
            slot.h2 = None;
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|broken| broken.into_inner())
}
