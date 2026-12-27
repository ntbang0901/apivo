//! Mở kết nối TCP: tìm địa chỉ rồi thử lần lượt.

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

/// Kết nối đã mở, có thể đang bọc trong TLS.
pub(crate) trait Io: AsyncRead + AsyncWrite + Send + Sync + Unpin {
    /// Socket nằm dưới cùng, để hỏi thẳng hệ điều hành về nó.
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

/// Còn địa chỉ khác để thử thì không đợi một địa chỉ câm quá lâu.
const PER_ADDRESS: Duration = Duration::from_secs(3);
/// Đủ cho một vòng đi về tới server ở bên kia trái đất.
const ROUND_TRIP: Duration = Duration::from_millis(500);

/// Tìm địa chỉ, nối tới, và ghi thời gian từng bước vào `trace`.
pub(crate) async fn dial(
    host: &str,
    port: u16,
    overrides: &[ResolveOverride],
    trace: &Trace,
) -> Result<TcpStream, HttpError> {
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
    // Request nhỏ phải đi ngay, không đợi gộp gói tin.
    stream.set_nodelay(true)?;
    Ok(stream)
}

async fn first_reachable(
    addresses: &[SocketAddr],
    first_limit: Option<Duration>,
) -> Result<TcpStream, (Option<SocketAddr>, io::Error)> {
    let mut failed = (None, io::Error::from(io::ErrorKind::AddrNotAvailable));
    for (at, address) in addresses.iter().enumerate() {
        let connecting = TcpStream::connect(address);
        let result = if at + 1 < addresses.len() {
            let limit = first_limit.unwrap_or(PER_ADDRESS);
            match tokio::time::timeout(limit, connecting).await {
                Ok(result) => result,
                Err(_) => Err(io::ErrorKind::TimedOut.into()),
            }
        } else {
            connecting.await
        };
        match result {
            Ok(stream) => return Ok(stream),
            Err(error) => failed = (Some(*address), error),
        }
    }
    Err(failed)
}

/// Gọi sau khi server đã đóng kết nối đàng hoàng (FIN): nó đóng trước khi request tới nơi, hay
/// sau khi nhận?
///
/// Nếu đóng trước, máy phía server trả lời dữ liệu tới muộn bằng một gói RST, chậm nhất là sau
/// một vòng đi về.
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

/// Phía kia cắt ngang kết nối (RST) thay vì đóng đàng hoàng. Ghi vào kết nối đã bị cắt thì hệ
/// điều hành báo `BrokenPipe`.
pub(crate) fn was_reset(error: &io::Error) -> bool {
    use io::ErrorKind as K;
    matches!(
        error.kind(),
        K::ConnectionReset | K::ConnectionAborted | K::BrokenPipe
    )
}

/// Lỗi khi đọc hoặc ghi trên kết nối đã mở.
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
