//! Xin đổi giao thức, và nhận lại kết nối khi server trả lời 101.

use std::{
    borrow::Cow,
    fmt, io,
    pin::Pin,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    task::{Context, Poll},
};

use bytes::{Buf, BytesMut};
use s1post_core::{Body, Request, WireUrl};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

use crate::net::BoxIo;

/// Có trong [`crate::SendOptions`] thì lần gửi xin đổi giao thức: request đi ra là một GET không body,
/// trên HTTP/1.1, mang thêm những header ở đây. Server trả lời 101 thì [`Upgrade::take`] có kết nối.
/// Các bản `clone` dùng chung chỗ nhận.
#[derive(Clone, Default)]
pub struct Upgrade {
    headers: Vec<(String, String)>,
    path: Option<String>,
    query: Vec<(String, String)>,
    given: Arc<Mutex<Given>>,
}

#[derive(Default)]
struct Given {
    asked: Option<WireUrl>,
    io: Option<Upgraded>,
}

impl Upgrade {
    /// `headers` thay những header cùng tên của request. `path` thay đường dẫn, `query` là những tham số
    /// nối thêm vào sau.
    pub fn new(
        headers: Vec<(String, String)>,
        path: Option<String>,
        query: Vec<(String, String)>,
    ) -> Self {
        Self {
            headers,
            path,
            query,
            given: Arc::default(),
        }
    }

    /// Kết nối đã đổi giao thức, chỉ lấy được một lần.
    pub fn take(&self) -> Option<Upgraded> {
        self.given().io.take()
    }

    /// Địa chỉ của request trước khi đường dẫn và tham số bị đổi.
    pub fn asked(&self) -> Option<WireUrl> {
        self.given().asked.clone()
    }

    pub(crate) fn prepare(&self, request: &mut Request) {
        self.given().asked = Some(request.url.clone());
        let plain = match request.url.scheme.as_str() {
            "ws" => Some("http"),
            "wss" => Some("https"),
            _ => None,
        };
        if let Some(plain) = plain {
            request.url.scheme = plain.into();
        }
        request.method = "GET".into();
        request.body = Body::empty();
        for name in ["Content-Length", "Transfer-Encoding"] {
            request.headers.remove(name);
        }
        if let Some(path) = &self.path {
            request.url.path.clone_from(path);
        }
        if !self.query.is_empty() {
            let typed = request.url.query.take().unwrap_or_default();
            let mut query = url::form_urlencoded::Serializer::new(typed);
            query.extend_pairs(&self.query);
            request.url.query = Some(query.finish());
        }
        for (name, _) in &self.headers {
            request.headers.remove(name);
        }
        for (name, value) in &self.headers {
            request.headers.push(name.as_str(), value.as_str());
        }
    }

    pub(crate) fn hand_over(&self, io: BoxIo, early: BytesMut) {
        self.given().io = Some(Upgraded { io, early });
    }

    fn given(&self) -> MutexGuard<'_, Given> {
        self.given.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// `ws://…` và `wss://…` viết lại thành `http://…` và `https://…`, địa chỉ khác giữ nguyên.
pub(crate) fn http_location(location: &str) -> Cow<'_, str> {
    for (socket, plain) in [("ws:", "http:"), ("wss:", "https:")] {
        let start = location.get(..socket.len());
        if start.is_some_and(|start| start.eq_ignore_ascii_case(socket)) {
            return format!("{plain}{}", &location[socket.len()..]).into();
        }
    }
    location.into()
}

/// Header thường mang token nên không in ra.
impl fmt::Debug for Upgrade {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("Upgrade").finish_non_exhaustive()
    }
}

/// Kết nối sau 101. Những byte server gửi liền sau câu trả lời được đọc ra trước.
pub struct Upgraded {
    io: BoxIo,
    early: BytesMut,
}

impl AsyncRead for Upgraded {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        out: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        if !self.early.is_empty() {
            let count = self.early.len().min(out.remaining());
            out.put_slice(&self.early[..count]);
            self.early.advance(count);
            return Poll::Ready(Ok(()));
        }
        Pin::new(&mut self.io).poll_read(cx, out)
    }
}

impl AsyncWrite for Upgraded {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        data: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.io).poll_write(cx, data)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.io).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.io).poll_shutdown(cx)
    }
}
