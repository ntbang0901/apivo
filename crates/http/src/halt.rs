use std::sync::atomic::{AtomicBool, Ordering};

use tokio::sync::Notify;

/// Nút dừng của một lần gửi, bấm từ nơi khác. Khác với bỏ future: phần đã nhận vẫn nằm trong lỗi
/// trả về.
#[derive(Default)]
pub struct Halt {
    stopped: AtomicBool,
    wake: Notify,
}

impl Halt {
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        self.wake.notify_waiters();
    }

    pub fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }

    pub async fn stopped(&self) {
        // Đăng ký trước rồi mới xem cờ, để lần bấm nằm giữa hai việc không bị lỡ.
        let pressed = self.wake.notified();
        if !self.is_stopped() {
            pressed.await;
        }
    }
}
