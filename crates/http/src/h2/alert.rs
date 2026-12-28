//! With TLS 1.3, the server rejects a client certificate after the handshake. The `h2` crate only keeps
//! the kind of an I/O error, so the OpenSSL message has to be copied as it is read.

use std::{
    io,
    pin::Pin,
    sync::{Arc, OnceLock},
    task::{Context, Poll},
};

use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

use crate::{HttpError, net::BoxIo, tls};

/// The TLS message of the first read error, if any.
pub(super) type Alert = Arc<OnceLock<String>>;

pub(super) struct Watched {
    io: BoxIo,
    alert: Alert,
}

impl Watched {
    pub fn new(io: BoxIo) -> (Self, Alert) {
        let alert = Alert::default();
        let watched = Self {
            io,
            alert: alert.clone(),
        };
        (watched, alert)
    }
}

/// When the connection dropped because of a TLS alert, report that instead of "connection closed".
pub(super) fn explain(alert: &Alert, error: HttpError, host: &str) -> HttpError {
    match alert.get() {
        Some(reason) if matches!(error, HttpError::Closed | HttpError::Io(_)) => HttpError::Tls {
            host: host.to_owned(),
            reason: reason.clone(),
        },
        _ => error,
    }
}

impl AsyncRead for Watched {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let read = Pin::new(&mut self.io).poll_read(cx, buf);
        if let Poll::Ready(Err(error)) = &read
            && let Some(reason) = tls::read_failure(error)
        {
            let _ = self.alert.set(reason);
        }
        read
    }
}

impl AsyncWrite for Watched {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.io).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.io).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.io).poll_shutdown(cx)
    }
}
