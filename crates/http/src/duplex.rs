//! Một stream HTTP/2 mở hai chiều: gửi thêm trong lúc đang nhận, cho giao thức như gRPC. Khác
//! [`Client::send`] ở chỗ body không biết trước và response không được gom lại.

use std::{future::poll_fn, sync::Arc, time::Duration};

use bytes::Bytes;
use h2::{Reason, RecvStream, SendStream, client::ResponseFuture};
use s1post_core::{Connection, Headers, HttpVersion, Request, SentRequest};

use crate::{
    Client, HttpError, SendOptions, VersionChoice,
    client::pass,
    h2::{self as wire, H2},
    hop::shared,
    pool::{Lease, Wire},
    prepare::outgoing,
    route::Route,
    trace::Trace,
    validate::validate,
};

pub struct Duplex {
    pub upload: Upload,
    pub download: Download,
    pub connection: Connection,
    /// Thời gian tra tên, nối TCP và bắt tay TLS. `None` khi dùng lại kết nối có sẵn.
    pub dns: Option<Duration>,
    pub tcp: Option<Duration>,
    pub tls: Option<Duration>,
    /// Header đã đi, đã đổi sang dạng HTTP/2.
    pub headers: Headers,
}

/// Chiều gửi. Bỏ đi mà chưa [`Upload::finish`] là hủy stream.
pub struct Upload {
    stream: SendStream<Bytes>,
    _keep: H2,
}

/// Chiều nhận. Bỏ đi giữa chừng là hủy stream, không đóng kết nối chung.
pub struct Download {
    response: Option<ResponseFuture>,
    body: Option<RecvStream>,
    host: String,
    /// Số byte đã đưa cho nơi gọi mà chưa trả lại cửa sổ.
    held: usize,
    keep: H2,
}

impl Client {
    /// Gửi phần đầu của `request` qua HTTP/2 và để stream mở. Body của `request` không được gửi:
    /// gửi bằng [`Upload::send`]. Không cookie, không theo chuyển hướng.
    pub async fn open(
        &self,
        mut request: Request,
        options: &SendOptions,
    ) -> Result<Duplex, HttpError> {
        let options = SendOptions {
            version: VersionChoice::Http2Direct,
            use_cookies: false,
            ..options.clone()
        };
        let trace = Arc::new(Trace::new(None));
        pass(&options, &mut request, false, &trace)?;
        validate(&request)?;
        let mut outgoing = outgoing(&request, &options, &[], None);
        outgoing.headers.remove("Content-Length");
        trace.begin(SentRequest {
            method: request.method.clone(),
            url: request.url.clone(),
            version: HttpVersion::Http2,
            headers: outgoing.headers.clone(),
            body: request.body.clone(),
            header_bytes: 0,
            body_bytes: 0,
        });
        let route = Route::plan(
            &self.inner,
            &request.url,
            &outgoing.headers,
            &options,
            false,
        )
        .await?;
        if route.keeps_proxy_login() {
            outgoing.headers.remove("Proxy-Authorization");
        }
        let host = request.url.host.clone();
        let mut fresh = false;
        loop {
            let Lease { wire, info } = shared(&self.inner, &route, fresh, &trace).await?;
            let Wire::H2(h2) = wire else {
                return Err(HttpError::Protocol("server không nói HTTP/2".into()));
            };
            let (built, headers) = wire::request(&request, &outgoing)?;
            match h2.open(built).await {
                Ok((response, stream)) => {
                    let (dns, tcp, tls) = trace.with(|c| (c.dns, c.tcp, c.tls));
                    return Ok(Duplex {
                        upload: Upload {
                            stream,
                            _keep: h2.clone(),
                        },
                        download: Download {
                            response: Some(response),
                            body: None,
                            host,
                            held: 0,
                            keep: h2,
                        },
                        connection: info,
                        dns,
                        tcp,
                        tls,
                        headers,
                    });
                }
                // Kết nối cũ đã chết mà chưa gửi được gì thì mở lại một lần.
                Err(_) if info.reused && !fresh => {
                    self.inner.pool.forget(&route.key, &h2);
                    fresh = true;
                }
                Err(error) => {
                    let failed = wire::failure(error, &host, false).error;
                    return Err(h2.explain(failed, &host));
                }
            }
        }
    }
}

impl Upload {
    /// Đợi server cho chỗ rồi gửi. `false` khi server không nhận nữa.
    pub async fn send(&mut self, mut data: Bytes) -> bool {
        while !data.is_empty() {
            self.stream.reserve_capacity(data.len());
            let Some(Ok(room)) = poll_fn(|cx| self.stream.poll_capacity(cx)).await else {
                return false;
            };
            let part = data.split_to(room.min(data.len()));
            if !part.is_empty() && self.stream.send_data(part, false).is_err() {
                return false;
            }
        }
        true
    }

    /// Báo là phía này đã gửi xong.
    pub fn finish(&mut self) {
        // Server đã đóng stream thì không còn gì để báo.
        let _ = self.stream.send_data(Bytes::new(), true);
    }

    pub fn cancel(&mut self) {
        self.stream.send_reset(Reason::CANCEL);
    }
}

impl Download {
    /// Mã HTTP và header của response. Gọi một lần, trước [`Download::data`].
    pub async fn head(&mut self) -> Result<(u16, Headers), HttpError> {
        let response = self.response.take().ok_or(HttpError::Closed)?;
        let (head, body) = response
            .await
            .map_err(|error| self.failure(error, false))?
            .into_parts();
        self.body = Some(body);
        Ok((head.status.as_u16(), wire::collect(&head.headers)))
    }

    /// Đoạn kế tiếp; `None` khi server đã gửi hết body. Đoạn trước được tính là xử lý xong lúc này,
    /// nên server gửi nhanh hơn nơi gọi đọc thì phải đợi.
    pub async fn data(&mut self) -> Result<Option<Bytes>, HttpError> {
        let Some(body) = self.body.as_mut() else {
            return Err(HttpError::Closed);
        };
        let _ = body.flow_control().release_capacity(self.held);
        self.held = 0;
        let Some(data) = body.data().await else {
            return Ok(None);
        };
        let data = data.map_err(|error| self.failure(error, true))?;
        self.held = data.len();
        Ok(Some(data))
    }

    /// Gọi sau khi [`Download::data`] trả `None`.
    pub async fn trailers(&mut self) -> Result<Headers, HttpError> {
        let Some(body) = self.body.as_mut() else {
            return Ok(Headers::new());
        };
        let trailers = body.trailers().await;
        let trailers = trailers.map_err(|error| self.failure(error, true))?;
        Ok(trailers.map(|map| wire::collect(&map)).unwrap_or_default())
    }

    fn failure(&self, error: ::h2::Error, answered: bool) -> HttpError {
        let failed = wire::failure(error, &self.host, answered).error;
        self.keep.explain(failed, &self.host)
    }
}
