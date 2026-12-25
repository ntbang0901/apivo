use std::time::Duration;

use tokio::sync::watch;

/// Thời gian chờ server cho phép gửi body. Server cũ không hiểu `Expect` sẽ im lặng, nên không
/// được chờ mãi.
const PATIENCE: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Signal {
    Wait,
    Go,
    Stop,
}

/// Cổng giữ body lại khi có `Expect: 100-continue`. Bên đọc mở cổng, bên ghi chờ.
pub(crate) struct Gate(watch::Sender<Signal>);

impl Gate {
    pub fn new(closed: bool) -> Self {
        let start = if closed { Signal::Wait } else { Signal::Go };
        Self(watch::Sender::new(start))
    }

    pub fn open(&self) {
        self.0.send_if_modified(|signal| {
            let waiting = *signal == Signal::Wait;
            if waiting {
                *signal = Signal::Go;
            }
            waiting
        });
    }

    /// Server đã trả lời xong mà không cần body.
    pub fn refuse(&self) {
        self.0.send_if_modified(|signal| {
            let waiting = *signal == Signal::Wait;
            if waiting {
                *signal = Signal::Stop;
            }
            waiting
        });
    }

    pub fn is_closed(&self) -> bool {
        *self.0.borrow() == Signal::Wait
    }

    /// Trả về có được gửi body không.
    pub async fn wait(&self) -> bool {
        let mut signal = self.0.subscribe();
        let changed = signal.wait_for(|s| *s != Signal::Wait);
        match tokio::time::timeout(PATIENCE, changed).await {
            Ok(Ok(signal)) => *signal == Signal::Go,
            _ => {
                self.open();
                true
            }
        }
    }
}
