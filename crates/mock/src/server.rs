//! Server HTTP của một mock đang chạy.

use std::{
    collections::VecDeque,
    convert::Infallible,
    io,
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    pin::Pin,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError, RwLock,
        atomic::{AtomicU64, Ordering},
    },
    task::{Context, Poll},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use bytes::Bytes;
use http_body_util::{BodyExt, LengthLimitError, Limited};
use hyper::{
    Request, Response,
    body::{Body, Frame, Incoming as Received, SizeHint},
    header::{HeaderName, HeaderValue},
    service::service_fn,
};
use hyper_util::{
    rt::{TokioExecutor, TokioIo},
    server::{conn::auto, graceful::GracefulShutdown},
};
use s1post_store::MockFaults;
use tokio::{
    net::TcpListener,
    sync::{mpsc, watch},
    task::{JoinHandle, JoinSet},
};

use crate::{
    answer::{Answer, Ask, Examples, Incoming, Reply, ReplyBody, error},
    cors,
    examples::choose,
    faults::{Gate, Judged},
    kept::{Bare, kept},
    log::{CallDetail, CallKind, CallRecord, Mask, Message, RawCall, Watcher},
    plan::Plan,
    port,
};

/// Header chỉ ra lời gọi này trong nhật ký, dạng `<số lần chạy>-<số thứ tự>`.
pub const MOCK_HEADER: &str = "X-S1post-Mock";
/// Chọn kịch bản cho riêng một lời gọi.
pub const SCENARIO_HEADER: &str = "x-mock-scenario";
pub(crate) const TOKEN_HEADER: &str = "x-s1post-token";
pub(crate) const PING: &str = "/__s1post/ping";
pub(crate) const STOP: &str = "/__s1post/stop";

const LARGEST_BODY: usize = 32 << 20;
/// Giữ bản chưa che của chừng này lời gọi mới nhất.
const KEPT_RAW: usize = 200;
/// Dừng mock thì đợi các câu trả lời đang gửi dở tới chừng này rồi cắt.
const LAST_WORDS: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortChoice {
    /// Cổng này, bận thì lấy cổng khác.
    Wanted(u16),
    /// Đúng cổng này.
    Exact(u16),
    Any,
}

pub struct Options {
    /// Số của lần chạy, nằm trong header nhận ra lời gọi.
    pub run: u64,
    /// Cho máy khác trong mạng gọi.
    pub lan: bool,
    /// Ai có token này thì hỏi và dừng được mock.
    pub token: String,
}

/// Cổng muốn dùng đang bận.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Busy {
    pub port: u16,
    pub holder: Option<String>,
}

struct Chosen {
    scenario: String,
    /// Lỗi giả chỉnh cho lần chạy này, thay cho lỗi ghi trong file.
    faults: Option<MockFaults>,
    gate: Gate,
}

struct Shared {
    plan: RwLock<Arc<Plan>>,
    chosen: Mutex<Chosen>,
    seq: AtomicU64,
    run: AtomicU64,
    options: Options,
    watcher: Arc<dyn Watcher>,
    mask: Arc<dyn Mask>,
    raw: Mutex<VecDeque<(u64, RawCall)>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Một mock đang nghe. Bỏ đi là ngừng nhận lời gọi.
pub struct Live {
    shared: Arc<Shared>,
    port: u16,
    busy: Option<Busy>,
    stopping: watch::Sender<bool>,
    accepting: Mutex<Vec<JoinHandle<()>>>,
}

impl Live {
    pub async fn start(
        plan: Plan,
        choice: PortChoice,
        options: Options,
        watcher: Arc<dyn Watcher>,
        mask: Arc<dyn Mask>,
    ) -> io::Result<Self> {
        let addresses: [IpAddr; 2] = if options.lan {
            [Ipv4Addr::UNSPECIFIED.into(), Ipv6Addr::UNSPECIFIED.into()]
        } else {
            [Ipv4Addr::LOCALHOST.into(), Ipv6Addr::LOCALHOST.into()]
        };
        let open = async |wanted: u16| {
            if port::is_taken_everywhere(wanted) {
                return Err(io::ErrorKind::AddrInUse.into());
            }
            port::bind(&addresses, wanted).await
        };
        let mut busy = None;
        let (port, listeners) = match choice {
            PortChoice::Exact(wanted) => open(wanted).await?,
            PortChoice::Any => port::bind(&addresses, 0).await?,
            PortChoice::Wanted(wanted) => match open(wanted).await {
                Err(error) if error.kind() == io::ErrorKind::AddrInUse => {
                    let holder = tokio::task::spawn_blocking(move || port::holder(wanted)).await?;
                    busy = Some(Busy {
                        port: wanted,
                        holder,
                    });
                    port::bind(&addresses, 0).await?
                }
                bound => bound?,
            },
        };
        let chosen = Chosen {
            scenario: plan.default_scenario().to_owned(),
            faults: None,
            gate: Gate::default(),
        };
        let shared = Arc::new(Shared {
            plan: RwLock::new(Arc::new(plan)),
            chosen: Mutex::new(chosen),
            seq: AtomicU64::new(0),
            run: AtomicU64::new(options.run),
            options,
            watcher,
            mask,
            raw: Mutex::default(),
        });
        let (stopping, stopped) = watch::channel(false);
        let accepting = listeners
            .into_iter()
            .map(|listener| tokio::spawn(accept(listener, shared.clone(), stopped.clone())))
            .collect();
        Ok(Self {
            shared,
            port,
            busy,
            stopping,
            accepting: Mutex::new(accepting),
        })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn busy(&self) -> Option<&Busy> {
        self.busy.as_ref()
    }

    pub fn plan(&self) -> Arc<Plan> {
        self.shared.plan()
    }

    /// Số của lần chạy khi nó chỉ có sau lúc đã nghe, vì nhật ký ghi cả cổng thật.
    pub fn record_as(&self, run: u64) {
        self.shared.run.store(run, Ordering::Relaxed);
    }

    /// Lời gọi còn nguyên giá trị bí mật, để người dùng tự bấm xem. `None` khi đã quá cũ.
    pub fn raw(&self, seq: u64) -> Option<RawCall> {
        let raw = lock(&self.shared.raw);
        let found = raw.iter().find(|(one, _)| *one == seq);
        found.map(|(_, call)| call.clone())
    }

    /// Số lời gọi đã nhận.
    pub fn calls(&self) -> u64 {
        self.shared.seq.load(Ordering::Relaxed)
    }

    /// Đổi nội dung mà không đóng cổng. Kịch bản đang chọn được giữ nếu vẫn còn.
    pub fn swap(&self, plan: Plan) {
        let mut chosen = lock(&self.shared.chosen);
        if !plan.has_scenario(&chosen.scenario) {
            chosen.scenario = plan.default_scenario().to_owned();
            chosen.faults = None;
        }
        *self
            .shared
            .plan
            .write()
            .unwrap_or_else(PoisonError::into_inner) = Arc::new(plan);
    }

    /// Đổi kịch bản từ lời gọi kế tiếp. Số đếm lỗi giả bắt đầu lại.
    pub fn use_scenario(&self, name: &str, faults: Option<MockFaults>) {
        let mut chosen = lock(&self.shared.chosen);
        name.clone_into(&mut chosen.scenario);
        chosen.faults = faults;
        chosen.gate = Gate::default();
    }

    /// Kịch bản đang chạy, và lỗi giả chỉnh riêng cho lần này.
    pub fn scenario(&self) -> (String, Option<MockFaults>) {
        let chosen = lock(&self.shared.chosen);
        (chosen.scenario.clone(), chosen.faults.clone())
    }

    /// Đóng cổng và cắt mọi kết nối còn lại.
    pub async fn stop(&self) {
        let _ = self.stopping.send(true);
        let accepting = std::mem::take(&mut *lock(&self.accepting));
        for task in accepting {
            let _ = task.await;
        }
    }
}

impl Shared {
    fn plan(&self) -> Arc<Plan> {
        let plan = self.plan.read().unwrap_or_else(PoisonError::into_inner);
        plan.clone()
    }
}

async fn accept(listener: TcpListener, shared: Arc<Shared>, mut stopped: watch::Receiver<bool>) {
    // Không bật `half_close`: bên gọi đóng đầu gửi là đã bỏ cuộc, kết nối đang bị treo phải được dọn.
    let server = auto::Builder::new(TokioExecutor::new());
    let graceful = GracefulShutdown::new();
    let mut connections = JoinSet::new();
    loop {
        let stream = tokio::select! {
            accepted = listener.accept() => accepted,
            // Bên gửi bị hủy cũng là tín hiệu dừng.
            _ = stopped.wait_for(|stop| *stop) => break,
        };
        // Hết file descriptor thì đợi một chút rồi nhận tiếp.
        let Ok((stream, _)) = stream else {
            tokio::time::sleep(Duration::from_millis(50)).await;
            continue;
        };
        let _ = stream.set_nodelay(true);
        let shared = shared.clone();
        let service = service_fn(move |request| serve(shared.clone(), request));
        let connection = server.serve_connection(TokioIo::new(stream), service);
        let watched = graceful.watch(connection.into_owned());
        connections.spawn(async move {
            let _ = watched.await;
        });
        while connections.try_join_next().is_some() {}
    }
    drop(listener);
    let _ = tokio::time::timeout(LAST_WORDS, graceful.shutdown()).await;
    connections.shutdown().await;
}

/// Kết nối bị đóng mà không trả lời.
#[derive(Debug, thiserror::Error)]
#[error("đóng kết nối")]
struct Closed;

enum Out {
    Full(Option<Bytes>),
    Stream(mpsc::Receiver<Bytes>),
    Cut {
        sent: Option<Bytes>,
        total: u64,
        waited: bool,
    },
}

impl Body for Out {
    type Data = Bytes;
    type Error = Closed;

    fn poll_frame(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Closed>>> {
        let data = |bytes| Poll::Ready(Some(Ok(Frame::data(bytes))));
        match self.get_mut() {
            Self::Full(body) => match body.take().filter(|bytes| !bytes.is_empty()) {
                Some(bytes) => data(bytes),
                None => Poll::Ready(None),
            },
            Self::Stream(parts) => match parts.poll_recv(context) {
                Poll::Ready(Some(bytes)) => data(bytes),
                Poll::Ready(None) => Poll::Ready(None),
                Poll::Pending => Poll::Pending,
            },
            Self::Cut { sent, waited, .. } => {
                if let Some(bytes) = sent.take().filter(|bytes| !bytes.is_empty()) {
                    return data(bytes);
                }
                // Nhường một lượt để phần đã đưa được ghi ra trước khi kết nối đóng.
                if !*waited {
                    *waited = true;
                    context.waker().wake_by_ref();
                    return Poll::Pending;
                }
                Poll::Ready(Some(Err(Closed)))
            }
        }
    }

    fn size_hint(&self) -> SizeHint {
        match self {
            Self::Full(body) => {
                SizeHint::with_exact(body.as_ref().map_or(0, |bytes| bytes.len() as u64))
            }
            Self::Cut { total, .. } => SizeHint::with_exact(*total),
            Self::Stream(_) => SizeHint::default(),
        }
    }
}

/// `true` đi kèm khi body lớn quá mức đọc nên bị bỏ.
async fn receive(request: Request<Received>) -> Result<(Incoming, bool), Infallible> {
    let (head, body) = request.into_parts();
    let headers = head.headers.iter().map(|(name, value)| {
        let value = String::from_utf8_lossy(value.as_bytes()).into_owned();
        (name.as_str().to_owned(), value)
    });
    let body = Limited::new(body, LARGEST_BODY).collect().await;
    let is_dropped = body
        .as_ref()
        .is_err_and(|error| error.is::<LengthLimitError>());
    let call = Incoming {
        method: head.method.as_str().to_owned(),
        path: head.uri.path().to_owned(),
        query: head.uri.query().map(str::to_owned),
        headers: headers.collect(),
        body: body.map(|whole| whole.to_bytes()).unwrap_or_default(),
    };
    Ok((call, is_dropped))
}

async fn serve(shared: Arc<Shared>, request: Request<Received>) -> Result<Response<Out>, Closed> {
    let started = Instant::now();
    let Ok((call, is_body_dropped)) = receive(request).await;
    if (call.path == PING || call.path == STOP)
        && call.header(TOKEN_HEADER) == Some(shared.options.token.as_str())
    {
        if call.path == STOP {
            shared.watcher.stop_asked();
        }
        let mock = shared.plan().id.clone();
        let body = serde_json::json!({ "mock": mock }).to_string();
        return Ok(Response::new(Out::Full(Some(body.into()))));
    }
    let seq = shared.seq.fetch_add(1, Ordering::Relaxed) + 1;
    let (mut reply, kind, scenario, fault) = decide(&shared, &call).await;
    if is_body_dropped {
        let megabytes = LARGEST_BODY >> 20;
        reply.why.notes.push(format!(
            "body của lời gọi lớn hơn {megabytes} MB nên mock không đọc"
        ));
    }
    let plan = shared.plan();
    if plan.cors {
        // Ví dụ lưu từ server thật mang header CORS của server đó; giữ lại là có hai nguồn được phép.
        reply.headers.retain(|(name, _)| !cors::is_own(name));
        let answered = reply.headers.iter().map(|(name, _)| name.as_str());
        let added = cors::headers(&call, answered.chain([MOCK_HEADER]));
        reply.headers.extend(added);
    }
    reply.headers.push((
        MOCK_HEADER.to_owned(),
        format!("{}-{seq}", shared.run.load(Ordering::Relaxed)),
    ));
    let elapsed = started.elapsed() + reply.delay;
    remember(&shared, seq, &call, &reply);
    let record = describe(&shared, &call, &reply, kind);
    shared.watcher.record(CallRecord {
        seq,
        elapsed_ms: u32::try_from(elapsed.as_millis()).unwrap_or(u32::MAX),
        scenario,
        fault,
        ..record
    });
    if !reply.delay.is_zero() {
        tokio::time::sleep(reply.delay).await;
    }
    let body = match reply.body {
        ReplyBody::Whole(bytes) => Out::Full(Some(bytes)),
        ReplyBody::Stream(parts) => Out::Stream(parts),
        ReplyBody::Cut { sent, total } => Out::Cut {
            sent: Some(sent),
            total: total as u64,
            waited: false,
        },
        ReplyBody::Close => return Err(Closed),
        ReplyBody::Hang => std::future::pending().await,
    };
    let mut response = Response::new(body);
    *response.status_mut() =
        hyper::StatusCode::from_u16(reply.status).unwrap_or(hyper::StatusCode::OK);
    for (name, value) in reply.headers {
        let name = HeaderName::from_bytes(name.as_bytes());
        let value = HeaderValue::from_bytes(value.as_bytes());
        if let (Ok(name), Ok(value)) = (name, value) {
            response.headers_mut().append(name, value);
        }
    }
    Ok(response)
}

/// Câu trả lời cho một lời gọi, kèm kịch bản và lỗi giả đã áp.
async fn decide(shared: &Shared, call: &Incoming) -> (Reply, CallKind, String, Option<String>) {
    let plan = shared.plan();
    let (current, adjusted) = {
        let chosen = lock(&shared.chosen);
        (chosen.scenario.clone(), chosen.faults.clone())
    };
    let asked = call.header(SCENARIO_HEADER).map(str::trim);
    let own = asked.filter(|name| plan.has_scenario(name));
    let name = own.unwrap_or(&current).to_owned();
    let scenario = plan.scenario(&name);
    if plan.cors && cors::is_preflight(call) && choose(&plan, call, scenario).found.is_err() {
        let mut reply = error(204, "", "");
        reply.headers.clear();
        reply.body = ReplyBody::Whole(Bytes::new());
        reply.why.note = Some("trả lời câu hỏi CORS của trình duyệt".into());
        return (reply, CallKind::System, name, None);
    }
    let faults = match (own, adjusted) {
        (None, Some(adjusted)) => adjusted,
        _ => scenario.map(|one| one.faults.clone()).unwrap_or_default(),
    };
    let judged: Judged = lock(&shared.chosen)
        .gate
        .judge(&faults, call, Instant::now());
    let mut reply = match judged.retry_after {
        Some(seconds) => {
            let mut reply = error(
                429,
                "mockRateLimitError",
                "gọi quá nhiều, hãy đợi rồi gọi lại",
            );
            reply
                .headers
                .push(("Retry-After".into(), seconds.to_string()));
            reply
        }
        None => {
            let ask = Ask {
                scenario,
                status: judged.status,
            };
            let reply = Examples(plan.clone()).answer(call, &ask).await;
            match judged.end {
                Some(end) => reply.ended(end),
                None => reply,
            }
        }
    };
    reply.delay = judged.delay;
    if let Some(wanted) = asked.filter(|_| own.is_none()) {
        reply.why.notes.push(format!(
            "không có kịch bản \"{wanted}\" nên dùng \"{name}\""
        ));
    }
    (reply, CallKind::Call, name, judged.label)
}

fn message(mask: &dyn Mask, headers: &[(String, String)], body: &[u8]) -> Message {
    let headers = headers
        .iter()
        .map(|(name, value)| (name.clone(), mask.field(name, value)))
        .collect();
    let kept = kept(mask, body);
    Message {
        headers,
        body: kept.text,
        base64: kept.base64,
        cut: kept.cut,
    }
}

fn remember(shared: &Shared, seq: u64, call: &Incoming, reply: &Reply) {
    let whole = RawCall {
        request: message(&Bare, &call.headers, &call.body),
        response: message(&Bare, &reply.headers, sent(reply)),
    };
    let mut raw = lock(&shared.raw);
    raw.push_back((seq, whole));
    if raw.len() > KEPT_RAW {
        raw.pop_front();
    }
}

/// Phần body tới được tay người gọi.
fn sent(reply: &Reply) -> &[u8] {
    match &reply.body {
        ReplyBody::Whole(bytes) => bytes,
        ReplyBody::Cut { sent, .. } => sent,
        ReplyBody::Stream(_) | ReplyBody::Close | ReplyBody::Hang => &[],
    }
}

fn describe(shared: &Shared, call: &Incoming, reply: &Reply, kind: CallKind) -> CallRecord {
    let mask = shared.mask.as_ref();
    let path = match &call.query {
        Some(query) => format!("{}?{query}", call.path),
        None => call.path.clone(),
    };
    let answered = !matches!(reply.body, ReplyBody::Close | ReplyBody::Hang);
    let why = &reply.why;
    let mut candidates = why.candidates.clone();
    for one in &mut candidates {
        for text in &mut one.why {
            *text = mask.body(text);
        }
    }
    let at = SystemTime::now().duration_since(UNIX_EPOCH);
    CallRecord {
        at: at.map_or(0, |since| since.as_millis() as u64),
        kind,
        method: call.method.clone(),
        path: mask.url(&path),
        status: if answered { reply.status } else { 0 },
        example: why.example.clone(),
        note: why.note.as_deref().map(|note| mask.body(note)),
        score: why.score,
        detail: Some(CallDetail {
            request: message(mask, &call.headers, &call.body),
            response: message(mask, &reply.headers, sent(reply)),
            candidates,
            notes: why.notes.iter().map(|note| mask.body(note)).collect(),
        }),
        ..CallRecord::default()
    }
}
