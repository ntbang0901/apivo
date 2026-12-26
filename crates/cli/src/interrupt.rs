//! Người dùng hoặc hệ thống đòi dừng giữa chừng.

use std::io;
#[cfg(unix)]
use std::{future, process::Command};

#[cfg(unix)]
use tokio::signal::unix::{Signal, SignalKind, signal};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Interrupt {
    /// Bấm Ctrl-C.
    Key,
    /// Tín hiệu SIGTERM, như của lệnh `timeout`, `docker stop` và nhiều hệ CI.
    #[cfg_attr(not(unix), allow(dead_code))]
    Terminate,
    /// Cửa sổ terminal bị đóng hoặc rớt SSH.
    #[cfg_attr(not(unix), allow(dead_code))]
    Hangup,
}

impl Interrupt {
    /// Mã thoát theo quy ước của shell: 128 cộng số tín hiệu.
    pub fn code(self) -> u8 {
        match self {
            Self::Key => 130,
            Self::Terminate => 143,
            Self::Hangup => 129,
        }
    }
}

/// Giữ nguyên suốt lần chạy, nếu không thì tín hiệu đến giữa hai collection bị bỏ lỡ.
#[cfg(unix)]
pub struct Interrupts {
    key: Signal,
    terminate: Signal,
    hangup: Option<Signal>,
}

#[cfg(unix)]
impl Interrupts {
    /// Từ lúc này tín hiệu dừng không còn tắt ngay chương trình.
    pub fn listen() -> io::Result<Self> {
        Ok(Self {
            key: signal(SignalKind::interrupt())?,
            terminate: signal(SignalKind::terminate())?,
            hangup: match ignores_hangup() {
                true => None,
                false => Some(signal(SignalKind::hangup())?),
            },
        })
    }

    pub async fn next(&mut self) -> Interrupt {
        let hangup = async {
            match &mut self.hangup {
                Some(signal) => signal.recv().await,
                None => future::pending().await,
            }
        };
        tokio::select! {
            _ = self.key.recv() => Interrupt::Key,
            _ = self.terminate.recv() => Interrupt::Terminate,
            _ = hangup => Interrupt::Hangup,
        }
    }
}

/// Lệnh chạy qua `nohup` phải sống tiếp khi terminal đóng, mà nghe tín hiệu này thì mất tác dụng của
/// `nohup`. Tiến trình con thừa hưởng việc bỏ qua tín hiệu, nên thử trên nó để khỏi cần mã unsafe.
#[cfg(unix)]
fn ignores_hangup() -> bool {
    let mut shell = Command::new("/bin/sh");
    let survived = shell.args(["-c", "kill -HUP $$"]).status();
    survived.is_ok_and(|status| status.success())
}

#[cfg(not(unix))]
pub struct Interrupts;

#[cfg(not(unix))]
impl Interrupts {
    pub fn listen() -> io::Result<Self> {
        Ok(Self)
    }

    pub async fn next(&mut self) -> Interrupt {
        if tokio::signal::ctrl_c().await.is_err() {
            std::future::pending::<()>().await;
        }
        Interrupt::Key
    }
}
