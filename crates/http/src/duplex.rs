//! An HTTP/2 stream open in both directions: more is sent while receiving, for protocols like gRPC.
//! Unlike [`Client::send`], the body is not known up front and the response is not collected.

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
    /// Time for DNS, TCP and the TLS handshake. `None` when an open connection was reused.
    pub dns: Option<Duration>,
    pub tcp: Option<Duration>,
    pub tls: Option<Duration>,
    /// The headers that went out, already in HTTP/2 form.
    pub headers: Headers,
}

/// The sending side. Dropping it before [`Upload::finish`] cancels the stream.
pub struct Upload {
    stream: SendStream<Bytes>,
    _keep: H2,
}

/// The receiving side. Dropping it early cancels the stream and keeps the shared connection open.
pub struct Download {
    response: Option<ResponseFuture>,
    body: Option<RecvStream>,
    host: String,
    /// Bytes given to the caller whose window has not been returned yet.
    held: usize,
    keep: H2,
}

impl Client {
    /// Sends the head of `request` over HTTP/2 and leaves the stream open. The body of `request` is not
    /// sent; use [`Upload::send`]. No cookies, no redirects.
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
                return Err(HttpError::Protocol(
                    "the server does not speak HTTP/2".into(),
                ));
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
                // The old connection died before anything was sent, so open a new one once.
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
    /// Waits for the server to make room, then sends. `false` when the server takes no more.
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

    /// Tells the server this side has finished sending.
    pub fn finish(&mut self) {
        // The server already closed the stream, so there is nobody to tell.
        let _ = self.stream.send_data(Bytes::new(), true);
    }

    pub fn cancel(&mut self) {
        self.stream.send_reset(Reason::CANCEL);
    }
}

impl Download {
    /// HTTP status and response headers. Call once, before [`Download::data`].
    pub async fn head(&mut self) -> Result<(u16, Headers), HttpError> {
        let response = self.response.take().ok_or(HttpError::Closed)?;
        let (head, body) = response
            .await
            .map_err(|error| self.failure(error, false))?
            .into_parts();
        self.body = Some(body);
        Ok((head.status.as_u16(), wire::collect(&head.headers)))
    }

    /// The next chunk; `None` once the server has sent the whole body. The previous chunk counts as
    /// handled at this point, so a server that sends faster than the caller reads has to wait.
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

    /// Call after [`Download::data`] returns `None`.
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
