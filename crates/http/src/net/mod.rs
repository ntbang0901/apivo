//! Opens TCP connections: resolves the addresses, then tries them in turn.

mod dns;
mod prefixed;

use std::{io, net::SocketAddr, time::Duration};

use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::TcpStream,
    time::Instant,
};
use tokio_openssl::SslStream;

pub(crate) use dns::{lookup, normalize};
pub(crate) use prefixed::Prefixed;

use crate::{HttpError, ResolveOverride, tls, trace::Trace};

/// An open connection, possibly wrapped in TLS.
pub(crate) trait Io: AsyncRead + AsyncWrite + Send + Sync + Unpin {
    /// The socket at the bottom, to ask the operating system about it directly.
    fn socket(&self) -> &TcpStream;
}
pub(crate) type BoxIo = Box<dyn Io>;

impl Io for TcpStream {
    fn socket(&self) -> &TcpStream {
        self
    }
}

impl Io for SslStream<BoxIo> {
    fn socket(&self) -> &TcpStream {
        self.get_ref().socket()
    }
}

/// With another address left to try, do not wait long on a silent one.
const PER_ADDRESS: Duration = Duration::from_secs(3);
/// The last address gets longer, but not the system default: macOS waits 75 seconds and Linux more than
/// two minutes before saying the host does not answer.
const LAST_ADDRESS: Duration = Duration::from_secs(30);
/// Enough for one round trip to a server on the other side of the world.
const ROUND_TRIP: Duration = Duration::from_millis(500);

/// Resolves, connects, and times each step into `trace`.
pub(crate) async fn dial(
    host: &str,
    port: u16,
    overrides: &[ResolveOverride],
    trace: &Trace,
) -> Result<TcpStream, HttpError> {
    trace.connect(host, port);
    let started = Instant::now();
    let found = lookup(host, port, overrides).await?;
    if found.asked_system {
        trace.with(|c| c.dns = Some(started.elapsed()));
        trace.touch();
    }
    let started = Instant::now();
    let result = first_reachable(&found.addresses, found.first_limit).await;
    trace.with(|c| c.tcp = Some(started.elapsed()));
    trace.touch();
    let stream = result.map_err(|(address, source)| HttpError::Connect {
        address: address.map_or_else(|| host.to_owned(), |a| a.to_string()),
        source,
    })?;
    // Small requests must leave at once, without waiting to be batched.
    stream.set_nodelay(true)?;
    Ok(stream)
}

async fn first_reachable(
    addresses: &[SocketAddr],
    first_limit: Option<Duration>,
) -> Result<TcpStream, (Option<SocketAddr>, io::Error)> {
    let mut failed = (None, io::Error::from(io::ErrorKind::AddrNotAvailable));
    for (at, address) in addresses.iter().enumerate() {
        let limit = match at + 1 < addresses.len() {
            true => first_limit.unwrap_or(PER_ADDRESS),
            false => LAST_ADDRESS,
        };
        let result = within(limit, TcpStream::connect(address)).await;
        match result {
            Ok(stream) => return Ok(stream),
            Err(error) => failed = (Some(*address), error),
        }
    }
    Err(failed)
}

async fn within<T>(
    limit: Duration,
    connecting: impl Future<Output = io::Result<T>>,
) -> io::Result<T> {
    let result = tokio::time::timeout(limit, connecting).await;
    result.unwrap_or_else(|_| Err(io::ErrorKind::TimedOut.into()))
}

/// Call after the server closed the connection cleanly (FIN): did it close before the request arrived,
/// or after receiving it?
///
/// If it closed first, the server's machine answers late data with an RST, at most one round trip
/// later.
pub(crate) async fn closed_before_arrival(socket: &TcpStream) -> bool {
    let deadline = Instant::now() + ROUND_TRIP;
    loop {
        if !matches!(socket.take_error(), Ok(None)) {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

/// The other side cut the connection (RST) instead of closing it cleanly. Writing to a connection
/// already cut is reported by the operating system as `BrokenPipe`.
pub(crate) fn was_reset(error: &io::Error) -> bool {
    use io::ErrorKind as K;
    matches!(
        error.kind(),
        K::ConnectionReset | K::ConnectionAborted | K::BrokenPipe
    )
}

/// Errors while reading or writing on an open connection.
pub(crate) fn read_error(error: io::Error, host: &str) -> HttpError {
    use io::ErrorKind as K;
    if let Some(reason) = tls::read_failure(&error) {
        return HttpError::Tls {
            host: host.to_owned(),
            reason,
        };
    }
    match error.kind() {
        K::ConnectionReset | K::ConnectionAborted | K::BrokenPipe | K::UnexpectedEof => {
            HttpError::Closed
        }
        _ => HttpError::Io(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_machine_that_never_answers_is_given_up_on() {
        let started = Instant::now();
        let error = within(LAST_ADDRESS, std::future::pending::<io::Result<()>>()).await;
        assert_eq!(error.unwrap_err().kind(), io::ErrorKind::TimedOut);
        assert_eq!(started.elapsed(), LAST_ADDRESS);
    }
}
