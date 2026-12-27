//! Máy đang chạy monitor có mạng không, và vừa ngủ giữa một lượt không.

use std::{
    net::UdpSocket,
    sync::atomic::{AtomicBool, AtomicI64, AtomicU32, Ordering},
    time::{Duration, Instant},
};

use s1post_local::now;

use crate::App;

/// Đồng hồ treo tường đi xa hơn đồng hồ đơn điệu chừng này thì máy đã ngủ.
const SLEPT: Duration = Duration::from_secs(30);
/// Vừa thức dậy thì mạng chưa lên ngay.
const NETWORK_WAIT: Duration = Duration::from_secs(60);

/// Đóng vai máy mất mạng hay vừa ngủ, để test không phải ngắt mạng hay cho máy ngủ thật.
#[derive(Default)]
pub struct Conditions {
    pub offline: AtomicBool,
    /// Số lượt tới sẽ thấy máy vừa ngủ giữa chừng.
    pub naps: AtomicU32,
    /// Mili giây đồng hồ treo tường đã đi thêm trong lúc đồng hồ đơn điệu đứng yên.
    pub asleep: AtomicI64,
    pub network_wait: Duration,
}

/// Lúc một lượt bắt đầu, theo cả hai đồng hồ.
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

/// Giờ treo tường. Khác đồng hồ đơn điệu ở chỗ nó đi cả khi máy ngủ.
pub(super) fn wall_clock(app: &App) -> i64 {
    now()
        + app
            .conditions()
            .map_or(0, |fake| fake.asleep.load(Ordering::SeqCst))
}

/// Máy có đường ra ngoài không. Chỉ hỏi bảng định tuyến, không gói tin nào được gửi.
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

/// Máy ngủ giữa chừng thì đồng hồ treo tường nhảy còn đồng hồ đơn điệu đứng yên.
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
