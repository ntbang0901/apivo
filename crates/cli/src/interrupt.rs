//! Người dùng hoặc hệ thống đòi dừng giữa chừng.

use std::io;

#[cfg(unix)]
use tokio::signal::unix::{Signal, SignalKind, signal};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Interrupt {
    /// Bấm Ctrl-C.
    Key,
    /// Tín hiệu SIGTERM, như của lệnh `timeout`, `docker stop` và nhiều hệ CI.
    #[cfg_attr(not(unix), allow(dead_code))]
    Terminate,
}

impl Interrupt {
    /// Mã thoát theo quy ước của shell: 128 cộng số tín hiệu.
    pub fn code(self) -> u8 {
        match self {
            Self::Key => 130,
            Self::Terminate => 143,
        }
    }
}

/// Giữ nguyên suốt lần chạy, nếu không thì tín hiệu đến giữa hai collection bị bỏ lỡ.
#[cfg(unix)]
pub struct Interrupts {
    key: Signal,
    terminate: Signal,
}

#[cfg(unix)]
impl Interrupts {
    /// Từ lúc này tín hiệu dừng không còn tắt ngay chương trình.
    pub fn listen() -> io::Result<Self> {
        Ok(Self {
            key: signal(SignalKind::interrupt())?,
            terminate: signal(SignalKind::terminate())?,
        })
    }

    pub async fn next(&mut self) -> Interrupt {
        tokio::select! {
            _ = self.key.recv() => Interrupt::Key,
            _ = self.terminate.recv() => Interrupt::Terminate,
        }
    }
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
