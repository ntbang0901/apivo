//! The HTTP server of a running mock.

use std::{
    collections::VecDeque,
    convert::Infallible,
    io,
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError, RwLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use apivo_runner::Datasets;
use apivo_store::MockFaults;
use bytes::Bytes;
use http_body_util::{BodyExt, LengthLimitError, Limited};
use hyper::{
    Request, Response,
    body::Incoming as Received,
    header::{HeaderName, HeaderValue},
    service::service_fn,
};
use hyper_util::{
    rt::{TokioExecutor, TokioIo},
    server::{conn::auto, graceful::GracefulShutdown},
};
use tokio::{
    net::TcpListener,
    sync::watch,
    task::{JoinHandle, JoinSet},
};

use crate::{
    answer::{Answer, Ask, Examples, Incoming, Reply, ReplyBody, error, fault},
    code::{Code, CodePlan, CodeProblem, HARD_BODY_LIMIT, State},
    cors,
    describe::{describe, raw},
    examples::choose,
    faults::{Gate, Judged},
    log::{CallKind, CallRecord, Mask, RawCall, Watcher},
    out::Out,
    plan::Plan,
    port,
    record::Recorder,
    running,
    stream::Closed,
};

/// A header identifying this call in the log, as `<run number>-<sequence number>`.
pub const MOCK_HEADER: &str = "X-Apivo-Mock";
/// The same header in responses kept from before the app was renamed.
pub const EARLIER_MOCK_HEADER: &str = "X-S1post-Mock";
/// Picks the scenario for one call.
pub const SCENARIO_HEADER: &str = "x-mock-scenario";
/// The session of a call when mock code keeps state per session. Without the header the cookie is used.
pub const SESSION_HEADER: &str = "x-mock-session";
pub const SESSION_COOKIE: &str = "pm_mock_session";
pub(crate) const TOKEN_HEADER: &str = "x-apivo-token";
pub(crate) const PING: &str = "/__apivo/ping";
pub(crate) const STOP: &str = "/__apivo/stop";
/// The token header and reserved paths of a mock still running from before the rename.
pub(crate) const EARLIER_CALLS: (&str, &str, &str) =
    ("x-s1post-token", "/__s1post/ping", "/__s1post/stop");

const LARGEST_BODY: usize = 32 << 20;
/// Keeps the unmasked copy of this many latest calls.
const KEPT_RAW: usize = 200;
/// Stopping a mock waits this long for answers being sent, then cuts them.
const LAST_WORDS: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortChoice {
    /// This port, or another one if it is busy.
    Wanted(u16),
    /// Exactly this port.
    Exact(u16),
    Any,
}

pub struct Options {
    /// The run number, part of the header identifying a call.
    pub run: u64,
    /// Let other machines on the network call.
    pub lan: bool,
    /// Whoever has this token can ask about and stop the mock.
    pub token: String,
    /// Datasets for `pm.datasets` in mock code.
    pub datasets: Option<Arc<dyn Datasets>>,
}

/// The wanted port is busy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Busy {
    pub port: u16,
    pub holder: Option<String>,
}

struct Chosen {
    scenario: String,
    /// Faults adjusted for this run, replacing the ones in the file.
    faults: Option<MockFaults>,
    gate: Gate,
}

struct Shared {
    plan: RwLock<Arc<Plan>>,
    chosen: Mutex<Chosen>,
    run: AtomicU64,
    options: Options,
    recorder: Recorder,
    raw: Mutex<VecDeque<(u64, RawCall)>>,
    /// Set when the mock answers with code.
    code: Mutex<Option<Code>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A listening mock. Dropping it stops taking calls.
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
        let recorder = Recorder {
            watcher,
            mask,
            seq: Arc::default(),
        };
        let code = match &plan.code {
            Some(code) => {
                let datasets = options.datasets.clone();
                Some(open_code(code.clone(), port, recorder.clone(), datasets)?)
            }
            None => None,
        };
        let shared = Arc::new(Shared {
            plan: RwLock::new(Arc::new(plan)),
            chosen: Mutex::new(chosen),
            run: AtomicU64::new(options.run),
            options,
            recorder,
            raw: Mutex::default(),
            code: Mutex::new(code),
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

    /// The run number when it is only known after listening, because the log records the real port too.
    pub fn record_as(&self, run: u64) {
        self.shared.run.store(run, Ordering::Relaxed);
    }

    /// A call with secrets intact, for the user to reveal. `None` once too old.
    pub fn raw(&self, seq: u64) -> Option<RawCall> {
        let raw = lock(&self.shared.raw);
        let found = raw.iter().find(|(one, _)| *one == seq);
        found.map(|(_, call)| call.clone())
    }

    /// Number of numbered log lines: calls, and with mock code also its printed lines.
    pub fn calls(&self) -> u64 {
        self.shared.recorder.seq.load(Ordering::Relaxed)
    }

    /// The state of mock code. `None` for a mock answering with examples.
    pub fn state(&self) -> Option<Arc<State>> {
        lock(&self.shared.code).as_ref().map(Code::state)
    }

    /// Where the code is failing. The last working version still answers.
    pub fn code_problem(&self) -> Option<CodeProblem> {
        lock(&self.shared.code).as_ref().and_then(Code::problem)
    }

    /// Changes the content without closing the port. The chosen scenario is kept if it still exists.
    pub fn swap(&self, plan: Plan) {
        let mut chosen = lock(&self.shared.chosen);
        if !plan.has_scenario(&chosen.scenario) {
            chosen.scenario = plan.default_scenario().to_owned();
            chosen.faults = None;
        }
        let mut code = lock(&self.shared.code);
        match (&plan.code, code.as_ref()) {
            (Some(next), Some(running)) => running.update(next.clone(), &chosen.scenario),
            (Some(next), None) => {
                *code = open_code(
                    next.clone(),
                    self.port,
                    self.shared.recorder.clone(),
                    self.shared.options.datasets.clone(),
                )
                .ok();
            }
            (None, _) => {
                if let Some(old) = code.take() {
                    old.stop();
                }
            }
        }
        *self
            .shared
            .plan
            .write()
            .unwrap_or_else(PoisonError::into_inner) = Arc::new(plan);
    }

    /// Switches scenario from the next call. Fault counters start over.
    pub fn use_scenario(&self, name: &str, faults: Option<MockFaults>) {
        let mut chosen = lock(&self.shared.chosen);
        name.clone_into(&mut chosen.scenario);
        chosen.faults = faults;
        chosen.gate = Gate::default();
    }

    /// The running scenario, and the faults adjusted for this run.
    pub fn scenario(&self) -> (String, Option<MockFaults>) {
        let chosen = lock(&self.shared.chosen);
        (chosen.scenario.clone(), chosen.faults.clone())
    }

    /// Closes the port and cuts every remaining connection.
    pub async fn stop(&self) {
        let _ = self.stopping.send(true);
        if let Some(code) = lock(&self.shared.code).as_ref() {
            code.stop();
        }
        let accepting = std::mem::take(&mut *lock(&self.accepting));
        for task in accepting {
            let _ = task.await;
        }
    }
}

fn open_code(
    plan: Arc<CodePlan>,
    port: u16,
    recorder: Recorder,
    datasets: Option<Arc<dyn Datasets>>,
) -> io::Result<Code> {
    Code::new(plan, port, recorder, datasets).map_err(|error| io::Error::other(error.to_string()))
}

impl Shared {
    fn plan(&self) -> Arc<Plan> {
        let plan = self.plan.read().unwrap_or_else(PoisonError::into_inner);
        plan.clone()
    }

    fn remember(&self, seq: u64, call: RawCall) {
        let mut raw = lock(&self.raw);
        raw.push_back((seq, call));
        if raw.len() > KEPT_RAW {
            raw.pop_front();
        }
    }
}

async fn accept(listener: TcpListener, shared: Arc<Shared>, mut stopped: watch::Receiver<bool>) {
    // `half_close` is off: a caller closing its sending side has given up, and a hanging connection must be cleared.
    let server = auto::Builder::new(TokioExecutor::new());
    let graceful = GracefulShutdown::new();
    let mut connections = JoinSet::new();
    loop {
        let stream = tokio::select! {
            accepted = listener.accept() => accepted,
            // A dropped sender is a stop signal too.
            _ = stopped.wait_for(|stop| *stop) => break,
        };
        // Out of file descriptors: wait a little, then accept again.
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

/// The `true` that comes with it means the body exceeded `limit` and was dropped.
async fn receive(request: Request<Received>, limit: usize) -> Result<(Incoming, bool), Infallible> {
    let (head, body) = request.into_parts();
    let headers = head.headers.iter().map(|(name, value)| {
        let value = String::from_utf8_lossy(value.as_bytes()).into_owned();
        (name.as_str().to_owned(), value)
    });
    let body = Limited::new(body, limit).collect().await;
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
    let is_code = shared.plan().code.is_some();
    let limit = if is_code {
        HARD_BODY_LIMIT
    } else {
        LARGEST_BODY
    };
    let Ok((call, is_body_dropped)) = receive(request, limit).await;
    let call = Arc::new(call);
    if (call.path == PING || call.path == STOP)
        && call.header(TOKEN_HEADER) == Some(shared.options.token.as_str())
    {
        if call.path == STOP {
            shared.recorder.watcher.stop_asked();
        }
        let mock = shared.plan().id.clone();
        let body = serde_json::json!({ "mock": mock }).to_string();
        return Ok(Response::new(Out::Full(Some(body.into()))));
    }
    let seq = shared.recorder.next();
    let (mut reply, kind, scenario, fault) = if is_body_dropped && is_code {
        let megabytes = HARD_BODY_LIMIT >> 20;
        let message = format!("the body is larger than {megabytes} MB");
        let reply = error(413, "mockPayloadTooLargeError", &message);
        let scenario = lock(&shared.chosen).scenario.clone();
        (reply, CallKind::Call, scenario, None)
    } else {
        decide(&shared, seq, &call).await
    };
    if is_body_dropped && !is_code {
        let megabytes = LARGEST_BODY >> 20;
        reply.why.notes.push(format!(
            "the call's body is larger than {megabytes} MB, so the mock did not read it"
        ));
    }
    let plan = shared.plan();
    if plan.cors {
        // Examples saved from a real server carry its CORS headers; keeping them would give two allowed origins.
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
    shared.remember(seq, raw(&call, &reply));
    let record = describe(shared.recorder.mask.as_ref(), &call, &reply, kind);
    shared.recorder.watcher.record(CallRecord {
        seq,
        elapsed_ms: u32::try_from(elapsed.as_millis()).unwrap_or(u32::MAX),
        scenario,
        fault,
        ..record
    });
    if !reply.delay.is_zero() {
        tokio::time::sleep(reply.delay).await;
    }
    let Some(body) = Out::of(reply.body)? else {
        return std::future::pending().await;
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

/// The answer for one call, with the scenario and fault applied.
async fn decide(
    shared: &Shared,
    seq: u64,
    call: &Arc<Incoming>,
) -> (Reply, CallKind, String, Option<String>) {
    let plan = shared.plan();
    let (current, adjusted) = {
        let chosen = lock(&shared.chosen);
        (chosen.scenario.clone(), chosen.faults.clone())
    };
    let asked = call.header(SCENARIO_HEADER).map(str::trim);
    let own = asked.filter(|name| plan.has_scenario(name));
    let name = own.unwrap_or(&current).to_owned();
    let scenario = plan.scenario(&name);
    let code = lock(&shared.code).clone();
    if plan.cors
        && cors::is_preflight(call)
        && (code.is_some() || choose(&plan, call, scenario).found.is_err())
    {
        let mut reply = error(204, "", "");
        reply.headers.clear();
        reply.body = ReplyBody::Whole(Bytes::new());
        reply.why.note = Some("answered the browser's CORS preflight request".into());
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
                "too many calls; wait, then try again",
            );
            reply
                .headers
                .push(("Retry-After".into(), seconds.to_string()));
            reply
        }
        None => {
            let reply = match (&code, judged.status) {
                // A fault returns at once, without running code.
                (Some(_), Some(status)) => fault(status),
                (Some(code), None) => answer_by_code(code, seq, &name, call).await,
                (None, status) => {
                    let ask = Ask { scenario, status };
                    Examples(plan.clone()).answer(call, &ask).await
                }
            };
            match judged.end {
                Some(end) => reply.ended(end),
                None => reply,
            }
        }
    };
    reply.delay = judged.delay;
    if let Some(wanted) = asked.filter(|_| own.is_none()) {
        reply.why.notes.push(format!(
            "there is no scenario \"{wanted}\", so \"{name}\" was used"
        ));
    }
    (reply, CallKind::Call, name, judged.label)
}

async fn answer_by_code(code: &Code, seq: u64, scenario: &str, call: &Arc<Incoming>) -> Reply {
    if !code.plan().sessions {
        return code.answer(seq, scenario, "", call.clone()).await;
    }
    let cookie = call.header("cookie").and_then(|cookies| {
        cookies.split(';').find_map(|one| {
            let (name, value) = one.trim().split_once('=')?;
            (name == SESSION_COOKIE).then_some(value)
        })
    });
    let asked = call.header(SESSION_HEADER).or(cookie).map(str::trim);
    if let Some(session) = asked.filter(|one| !one.is_empty()) {
        return code.answer(seq, scenario, session, call.clone()).await;
    }
    let session = running::new_token();
    let mut reply = code.answer(seq, scenario, &session, call.clone()).await;
    reply.headers.push((
        "Set-Cookie".into(),
        format!("{SESSION_COOKIE}={session}; Path=/; HttpOnly"),
    ));
    reply
}
