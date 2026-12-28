//! One request and response on an HTTP/2 stream.

mod alert;
mod reason;
mod request;

use std::{
    future::{Future, poll_fn},
    pin::pin,
    sync::Arc,
    task::{Context, Poll, Waker},
    time::Instant,
};

use bytes::Bytes;
use h2::{Reason, RecvStream, SendStream, client};
use http::HeaderMap;
use s1post_core::{Headers, HttpVersion, Response};
use tokio::task::JoinHandle;

use alert::{Alert, Watched};

pub(crate) use reason::failure;
pub(crate) use request::{request, size};

use crate::{
    HttpError, Progress, SendOptions,
    body::BodyReader,
    error::tagged,
    failure::Failure,
    gate::Gate,
    h1::{end, push, text},
    net::BoxIo,
    prepare::{Framing, Outgoing},
    redirect,
    sink::BodySink,
    trace::Trace,
};

/// A large receive window keeps downloads fast even on high-latency links.
const STREAM_WINDOW: u32 = 4 << 20;
const CONNECTION_WINDOW: u32 = 16 << 20;
const MAX_HEADERS: u32 = 8 << 20;

/// Clones share one connection. It closes when the last one is gone.
#[derive(Clone)]
pub(crate) struct H2 {
    sender: client::SendRequest<Bytes>,
    driver: Arc<Driver>,
    alert: Alert,
}

struct Driver(JoinHandle<()>);

impl Drop for Driver {
    fn drop(&mut self) {
        self.0.abort();
    }
}

impl H2 {
    pub async fn start(io: BoxIo, host: &str) -> Result<Self, HttpError> {
        let mut builder = client::Builder::new();
        builder
            .enable_push(false)
            // Until SETTINGS arrives, the number of concurrent streams the server allows is unknown.
            // Flooding it from the start gets them refused in bulk.
            .initial_max_send_streams(1)
            .initial_window_size(STREAM_WINDOW)
            .initial_connection_window_size(CONNECTION_WINDOW)
            .max_header_list_size(MAX_HEADERS);
        let (io, alert) = Watched::new(io);
        let (sender, connection) = builder
            .handshake::<_, Bytes>(io)
            .await
            .map_err(|error| alert::explain(&alert, failure(error, host, false).error, host))?;
        // A separate task drives every stream. Connection errors already reach each stream, so there
        // is nothing to report here.
        let driver = tokio::spawn(async move {
            let _ = connection.await;
        });
        Ok(Self {
            sender,
            driver: Arc::new(Driver(driver)),
            alert,
        })
    }

    pub fn explain(&self, error: HttpError, host: &str) -> HttpError {
        alert::explain(&self.alert, error, host)
    }

    pub fn is_alive(&mut self) -> bool {
        let mut cx = Context::from_waker(Waker::noop());
        !self.driver.0.is_finished()
            && !matches!(self.sender.poll_ready(&mut cx), Poll::Ready(Err(_)))
    }

    pub fn is_same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.driver, &other.driver)
    }

    /// Whether anyone besides the pool still holds this connection.
    pub fn is_shared(&self) -> bool {
        Arc::strong_count(&self.driver) > 1
    }

    /// Opens a stream whose sending side is not closed yet.
    pub async fn open(
        &self,
        request: http::Request<()>,
    ) -> Result<(client::ResponseFuture, SendStream<Bytes>), h2::Error> {
        let mut sender = self.sender.clone().ready().await?;
        sender.send_request(request, false)
    }

    pub async fn exchange(
        self,
        request: http::Request<()>,
        body: BodyReader,
        outgoing: &Outgoing,
        options: &SendOptions,
        host: &str,
        trace: &Trace,
    ) -> Result<(), Failure> {
        let fail = |error| failure(error, host, false);
        let mut sender = self.sender.clone().ready().await.map_err(fail)?;
        trace.send();
        let has_body = outgoing.framing != Framing::None;
        let (response, stream) = sender.send_request(request, !has_body).map_err(fail)?;
        let gate = Gate::new(outgoing.expect_continue);

        let mut sending = pin!(async {
            if has_body {
                transmit(stream, body, &gate, trace).await?;
            }
            trace.with(|c| c.sent = Some(Instant::now()));
            Ok(())
        });
        let mut receiving = pin!(receive(response, options, &gate, host, trace));
        let mut active = true;
        let exchanged = poll_fn(|cx| {
            if active && let Poll::Ready(result) = sending.as_mut().poll(cx) {
                active = false;
                // The server takes no more (None), so keep reading: it may already have finished answering.
                if let Err(Some(error)) = result {
                    return Poll::Ready(Err(Failure::give_up(error)));
                }
            }
            receiving.as_mut().poll(cx)
        })
        .await;
        exchanged.map_err(|mut failure| {
            failure.error = self.explain(failure.error, host);
            failure
        })
    }
}

async fn transmit(
    mut stream: SendStream<Bytes>,
    mut body: BodyReader,
    gate: &Gate,
    trace: &Trace,
) -> Result<(), Option<HttpError>> {
    if gate.is_closed() && !gate.wait().await {
        return Err(None);
    }
    while let Some(mut piece) = body.next().await.map_err(Some)? {
        while !piece.is_empty() {
            stream.reserve_capacity(piece.len());
            let room = poll_fn(|cx| stream.poll_capacity(cx)).await;
            let room = room.and_then(Result::ok).ok_or(None)?.min(piece.len());
            if room > 0 {
                let part = piece.split_to(room);
                trace.with(|c| c.request.body_bytes += part.len() as u64);
                stream.send_data(part, false).map_err(|_| None)?;
                trace.touch();
            }
        }
    }
    stream.send_data(Bytes::new(), true).map_err(|_| None)
}

async fn receive(
    mut response: client::ResponseFuture,
    options: &SendOptions,
    gate: &Gate,
    host: &str,
    trace: &Trace,
) -> Result<(), Failure> {
    let fail = |error| failure(error, host, false);
    if gate.is_closed() {
        while let Some(interim) = poll_fn(|cx| response.poll_informational(cx)).await {
            if interim.map_err(fail)?.status() == 100 {
                gate.open();
            }
        }
    }
    let (head, mut body) = response.await.map_err(fail)?.into_parts();
    gate.refuse();
    trace.touch();
    trace.with(|c| {
        c.heard = true;
        c.first_byte = Some(Instant::now());
    });

    let status = head.status.as_u16();
    let headers = collect(&head.headers);
    let header_bytes = size(&headers) + ":status".len() + 3;
    if let Some(limit) = options.max_headers
        && header_bytes > limit
    {
        return Err(Failure::give_up(HttpError::HeadersTooLarge { limit }));
    }
    if let Some(observer) = &options.observer {
        let headers = headers.clone();
        observer.on_progress(Progress::Started { status, headers });
    }
    let skim = redirect::skim(status, &headers, options);
    let limit = redirect::body_limit(skim.as_ref(), options);
    let sink = BodySink::new(&headers, limit, options.observer.clone());
    let response = Response {
        status,
        reason: String::new(),
        version: HttpVersion::Http2,
        headers,
        trailers: Headers::new(),
        body: Bytes::new(),
        header_bytes: header_bytes as u64,
        body_bytes: 0,
        decode_error: None,
    };
    trace.answer(response, sink);

    let reading = read_body(&mut body, host, trace);
    match skim {
        None => reading.await,
        // Abandoning it cancels only this stream; the connection stays usable.
        Some(skim) => {
            skim.whole(reading).await;
            Ok(())
        }
    }
}

async fn read_body(body: &mut RecvStream, host: &str, trace: &Trace) -> Result<(), Failure> {
    let fail = |error: h2::Error| {
        let wrong_length = (!error.is_remote() && error.reason() == Some(Reason::PROTOCOL_ERROR))
            .then(|| wrong_length(trace))
            .flatten();
        wrong_length.unwrap_or_else(|| failure(error, host, true))
    };
    while let Some(data) = body.data().await {
        let data = data.map_err(fail)?;
        trace.touch();
        push(trace, &data).map_err(Failure::give_up)?;
        let _ = body.flow_control().release_capacity(data.len());
    }
    if let Some(trailers) = body.trailers().await.map_err(fail)? {
        trace.with(|c| {
            if let Some(response) = &mut c.response {
                response.trailers = collect(&trailers);
            }
        });
    }
    end(trace).map_err(Failure::give_up)
}

/// The h2 library only reports "protocol error" when the body does not match `Content-Length`.
fn wrong_length(trace: &Trace) -> Option<Failure> {
    let (declared, received) = trace.with(|c| {
        let headers = &c.response.as_ref()?.headers;
        let declared: u64 = headers.get("Content-Length")?.parse().ok()?;
        Some((declared, c.sink.as_ref()?.received()))
    })?;
    (declared != received).then(|| {
        // The real length is not given: the library holds back the mismatching chunk, so the count so far is partial.
        let reason = format!("the body is not the {declared} bytes declared by Content-Length");
        Failure::give_up(HttpError::Protocol(tagged(
            &reason,
            "ERR_HTTP2_STREAM_ERROR",
        )))
    })
}

pub(crate) fn collect(map: &HeaderMap) -> Headers {
    map.iter()
        .map(|(name, value)| (name.as_str(), text(value.as_bytes())))
        .collect()
}
