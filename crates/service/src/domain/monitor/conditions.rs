//! Whether this machine has network, and whether it just slept during a run.

use std::{
    net::UdpSocket,
    sync::atomic::{AtomicBool, AtomicI64, AtomicU32, Ordering},
    time::{Duration, Instant},
};

use s1post_local::now;

use crate::App;

/// The wall clock moving this much further than the monotonic one means the machine slept.
const SLEPT: Duration = Duration::from_secs(30);
/// Just after waking the network is not up yet.
const NETWORK_WAIT: Duration = Duration::from_secs(60);

/// Fakes a lost network or a sleep, so tests need neither.
#[derive(Default)]
pub struct Conditions {
    pub offline: AtomicBool,
    /// How many upcoming checks will report a sleep midway.
    pub naps: AtomicU32,
    /// Milliseconds the wall clock moved while the monotonic one stood still.
    pub asleep: AtomicI64,
    pub network_wait: Duration,
}

/// When a run started, on both clocks.
pub(super) struct Since {
    wall: i64,
    steady: Instant,
}

impl Since {
    pub fn now() -> Self {
        Self {
            wall: now(),
            steady: Instant::now(),
        }
    }
}

/// Wall-clock time. Unlike the monotonic clock it advances during sleep.
pub(super) fn wall_clock(app: &App) -> i64 {
    now()
        + app
            .conditions()
            .map_or(0, |fake| fake.asleep.load(Ordering::SeqCst))
}

/// Whether there is a route out. Only asks the routing table; no packet is sent.
pub(super) fn has_route(app: &App) -> bool {
    if let Some(fake) = app.conditions() {
        return !fake.offline.load(Ordering::SeqCst);
    }
    [("0.0.0.0:0", "192.0.2.1:9"), ("[::]:0", "[2001:db8::1]:9")]
        .into_iter()
        .any(|(own, far)| UdpSocket::bind(own).is_ok_and(|socket| socket.connect(far).is_ok()))
}

pub(super) fn network_wait(app: &App) -> Duration {
    app.conditions()
        .map_or(NETWORK_WAIT, |fake| fake.network_wait)
}

/// After a sleep the wall clock jumps while the monotonic one stands still.
pub(super) fn has_slept(app: &App, since: &Since) -> bool {
    if let Some(fake) = app.conditions() {
        let used = |left: u32| left.checked_sub(1);
        return fake
            .naps
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, used)
            .is_ok();
    }
    let wall = u128::try_from(now() - since.wall).unwrap_or_default();
    wall > since.steady.elapsed().as_millis() + SLEPT.as_millis()
}
