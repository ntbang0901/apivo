//! Một lượt request và response trên một stream HTTP/2.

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

pub(crate) use request::{request, size};

use crate::{
    HttpError, Progress, SendOptions,
    body::BodyReader,
    failure::{Advice, Failure},
    gate::Gate,
    h1::{end, push, text},
    net::{BoxIo, read_error},
    prepare::{Framing, Outgoing},
    redirect,
    sink::BodySink,
    trace::Trace,
};

/// Cửa sổ nhận lớn để tải nhanh cả khi đường truyền có độ trễ cao.
const STREAM_WINDOW: u32 = 4 << 20;
const CONNECTION_WINDOW: u32 = 16 << 20;
const MAX_HEADERS: u32 = 8 << 20;

/// Bản `clone` dùng chung một kết nối. Bản cuối cùng mất đi thì kết nối đóng.
#[derive(Clone)]
pub(crate) struct H2 {
    sender: client::SendRequest<Bytes>,
    driver: Arc<Driver>,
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
            // Chưa nhận SETTINGS thì chưa biết server cho bao nhiêu stream cùng lúc. Gửi ồ ạt
            // ngay từ đầu sẽ bị từ chối hàng loạt.
            .initial_max_send_streams(1)
            .initial_window_size(STREAM_WINDOW)
            .initial_connection_window_size(CONNECTION_WINDOW)
            .max_header_list_size(MAX_HEADERS);
        let (sender, connection) = builder
            .handshake::<_, Bytes>(io)
            .await
            .map_err(|error| failure(error, host).error)?;
        // Một tác vụ riêng giữ nhịp cho mọi stream. Lỗi của kết nối tới tay từng stream rồi
        // nên ở đây không cần báo lại.
        let driver = tokio::spawn(async move {
            let _ = connection.await;
        });
        Ok(Self {
            sender,
            driver: Arc::new(Driver(driver)),
        })
    }

    pub fn is_alive(&mut self) -> bool {
        let mut cx = Context::from_waker(Waker::noop());
        !self.driver.0.is_finished()
            && !matches!(self.sender.poll_ready(&mut cx), Poll::Ready(Err(_)))
    }

    pub fn is_same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.driver, &other.driver)
    }

    /// Ngoài bản trong kho còn ai giữ kết nối này không.
    pub fn is_shared(&self) -> bool {
        Arc::strong_count(&self.driver) > 1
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
        let fail = |error| failure(error, host);
        let mut sender = self.sender.clone().ready().await.map_err(fail)?;
        trace.with(|c| c.send_from = Some(Instant::now()));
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
        poll_fn(|cx| {
            if active && let Poll::Ready(result) = sending.as_mut().poll(cx) {
                active = false;
                // Server không nhận nữa (None) thì cứ đọc tiếp: nó có thể đã trả lời xong.
                if let Err(Some(error)) = result {
                    return Poll::Ready(Err(Failure::give_up(error)));
                }
            }
            receiving.as_mut().poll(cx)
        })
        .await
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
    let fail = |error| failure(error, host);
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
        // Bỏ dở thì chỉ stream này bị hủy, kết nối vẫn dùng tiếp được.
        Some(skim) => {
            skim.whole(reading).await;
            Ok(())
        }
    }
}

async fn read_body(body: &mut RecvStream, host: &str, trace: &Trace) -> Result<(), Failure> {
    let fail = |error| failure(error, host);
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

fn collect(map: &HeaderMap) -> Headers {
    map.iter()
        .map(|(name, value)| (name.as_str(), text(value.as_bytes())))
        .collect()
}

fn failure(error: h2::Error, host: &str) -> Failure {
    let advice = match error.reason() {
        Some(Reason::HTTP_1_1_REQUIRED) if error.is_remote() => Advice::UseHttp1,
        Some(Reason::REFUSED_STREAM) if error.is_remote() => Advice::NotProcessed,
        Some(Reason::NO_ERROR) if error.is_go_away() => Advice::NotProcessed,
        // GOAWAY chỉ làm hỏng những stream mà server ghi là chưa xử lý.
        _ if error.is_go_away() && error.is_remote() => Advice::Stale,
        _ if error.is_go_away() || error.is_io() => Advice::Unknown,
        _ => Advice::GiveUp,
    };
    let error = match error.reason() {
        Some(reason) if error.is_remote() => {
            let what = if error.is_go_away() {
                "đóng kết nối"
            } else {
                "hủy stream"
            };
            HttpError::Protocol(format!("server {what} HTTP/2: {reason}"))
        }
        Some(reason) => HttpError::Protocol(format!(
            "dữ liệu không đúng chuẩn HTTP/2, có thể server chỉ nói HTTP/1.1: {reason}"
        )),
        None if error.is_io() => error
            .into_io()
            .map_or(HttpError::Closed, |io| read_error(io, host)),
        None => HttpError::Protocol(format!("lỗi HTTP/2: {error}")),
    };
    Failure { error, advice }
}
