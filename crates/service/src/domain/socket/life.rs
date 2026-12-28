//! A session's life: connect, receive, reconnect when dropped.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use s1post_inspect::payload::{PayloadKind, guess};
use s1post_local::now;
use s1post_model::Listen;
use s1post_runner::Redactor;
use s1post_socket::{ClosedBy, Handshake, Notice};
use s1post_store::{Doc, WebSocketDoc};
use serde_json::Value;
use tokio::sync::oneshot;

use super::{
    SocketClosed, SocketEnd, SocketRetry, SocketState, SocketView,
    open::{Opened, not_sent, open},
    session::{Link, Session},
};
use crate::{
    ApiError,
    ctx::Ctx,
    domain::{
        asks::Replies,
        console::{ConsoleBody, Level},
        request::{
            Place, keep_scripts,
            plan::Plan,
            recorder::Recorder,
            report::{SendReport, SendState},
        },
    },
    live::{NewMessage, Side},
    space::lock,
};

/// Connected this long, the next drop gets the full number of retries again.
const STEADY: Duration = Duration::from_secs(30);
const INTERVAL_MS: u32 = 5000;
const MAX_MB: u32 = 64;

/// The connection's largest message size, in MB. 0 means any.
pub(super) fn max_mb(doc: &WebSocketDoc) -> u32 {
    doc.connection.max_message_mb.unwrap_or(MAX_MB)
}

pub(super) fn bytes_of(megabytes: u32) -> usize {
    megabytes as usize * 1024 * 1024
}

/// Rounded up, so a message slightly over is not reported as equal.
pub(super) fn megabytes(bytes: usize) -> usize {
    bytes.div_ceil(1024 * 1024)
}

pub(super) async fn connect(
    ctx: Ctx,
    name: String,
    doc: WebSocketDoc,
    place: Place,
) -> Result<SocketView, ApiError> {
    let space = ctx.space()?.clone();
    let log = space.logs.open(&ctx, &name)?;
    let claimed = space.sockets.claim(&name, doc, log);
    if claimed.is_err() && space.sockets.get(&name).is_none() {
        space.logs.remove(&name);
    }
    let (session, old) = claimed?;
    if let Some(old) = old {
        old.end().await;
        session.protect(old.vaulted());
    }
    let (first, answered) = oneshot::channel();
    let task = tokio::spawn(live(ctx, session.clone(), place, first));
    lock(&session.state).task = Some(task);
    // The session answers this call exactly once: connected, rejected or abandoned.
    let _ = answered.await;
    Ok(session.view())
}

async fn live(ctx: Ctx, session: Arc<Session>, place: Place, first: oneshot::Sender<()>) {
    let connection = lock(&session.state).view.doc.connection.clone();
    let most = connection.reconnect_attempts.unwrap_or_default();
    let interval = connection.reconnect_interval_ms.unwrap_or(INTERVAL_MS);
    let mut first = Some(first);
    let mut attempt = 0;
    let mut was_open = false;
    while session.goodbye().is_none() {
        update(&session, |view| {
            view.state = SocketState::Connecting;
            view.retry = None;
        });
        session.tell(&ctx);
        if !session.log.is_empty() {
            session.note("Reconnected");
        }
        match dial(&ctx, &session, &place).await {
            Ok(dialed) => {
                was_open = true;
                let since = Instant::now();
                let again = relay(&ctx, &session, dialed, &mut first).await;
                if since.elapsed() >= STEADY {
                    attempt = 0;
                }
                if !again {
                    break;
                }
            }
            Err(report) => {
                let again = attempt > 0 && worth_retrying(&report);
                // If the user gives up while reconnecting, keep the answer from the successful
                // connection.
                if !(was_open && report.state == SendState::Cancelled) {
                    if let Some(error) = &report.error
                        && !session.log.is_empty()
                    {
                        session.note(format!("Could not connect yet: {}", error.message));
                    }
                    update(&session, |view| {
                        view.report = Some(report);
                        // The previous drop is no longer why this session stops.
                        view.closed = None;
                    });
                }
                if !again {
                    break;
                }
            }
        }
        if session.goodbye().is_some() || attempt >= most {
            break;
        }
        attempt += 1;
        update(&session, |view| {
            view.state = SocketState::Waiting;
            view.retry = Some(SocketRetry {
                attempt,
                of: most,
                at: now() + i64::from(interval),
            });
        });
        session.tell(&ctx);
        answer(&mut first);
        tokio::select! {
            () = tokio::time::sleep(Duration::from_millis(interval.into())) => {}
            () = session.retry.notified() => {}
            () = session.given_up.notified() => {}
        }
    }
    let left = was_open && session.goodbye().is_some();
    update(&session, |view| {
        view.state = SocketState::Closed;
        view.retry = None;
        let by_app = |closed: &SocketClosed| closed.by == SocketEnd::App;
        if left && !view.closed.as_ref().is_some_and(by_app) {
            view.closed = Some(SocketClosed {
                code: None,
                reason: String::new(),
                by: SocketEnd::App,
            });
        }
    });
    session.tell(&ctx);
    answer(&mut first);
}

fn update(session: &Session, change: impl FnOnce(&mut SocketView)) {
    change(&mut lock(&session.state).view);
}

fn answer(first: &mut Option<oneshot::Sender<()>>) {
    if let Some(first) = first.take() {
        let _ = first.send(());
    }
}

struct Dialed {
    opened: Opened,
    redactor: Redactor,
}

#[allow(clippy::result_large_err)]
async fn dial(ctx: &Ctx, session: &Session, place: &Place) -> Result<Dialed, SendReport> {
    let doc = lock(&session.state).view.doc.clone();
    let at = now();
    let plan = Plan::of(ctx, Doc::WebSocket(Box::new(doc)), place).await;
    let mut plan = plan.map_err(|error| not_sent(at, error))?;
    // A post-response script has nowhere to run: a connection has no "response" in that sense.
    keep_scripts(&mut plan.collection, |event| {
        event.listen == Listen::PreRequest
    });
    let recorder = Recorder::new(ctx.clone(), Some(session.name.clone()), &plan);
    let recorder = Arc::new(recorder.seeded(session.vaulted()));
    let handshake = Handshake::new(vec![]);
    let opened = open(
        ctx,
        &plan,
        recorder.clone(),
        &Replies::of_send(&session.name),
        &handshake,
        None,
        vec![],
        &session.given_up,
    )
    .await;
    session.protect(recorder.vaulted());
    let redactor = recorder.redactor();
    opened.map(|opened| Dialed { opened, redactor })
}

/// Retry only when the server is unreachable or failing, not when it refused.
fn worth_retrying(report: &SendReport) -> bool {
    let status = report.response.as_ref().map(|response| response.status);
    report.state == SendState::Failed && status.is_none_or(|status| status >= 500)
}

/// Holds the connection until it closes. `true` when it should reconnect.
async fn relay(
    ctx: &Ctx,
    session: &Session,
    dialed: Dialed,
    first: &mut Option<oneshot::Sender<()>>,
) -> bool {
    let Dialed { opened, redactor } = dialed;
    let max = bytes_of(max_mb(&lock(&session.state).view.doc));
    let stream = s1post_socket::stream(opened.io, max).await;
    let (handle, mut notices) = s1post_socket::run(stream);
    let mut url = opened.url.clone();
    url.scheme = url.scheme.replace("http", "ws");
    // Tokens often sit in the address, since browsers cannot set headers on WebSocket.
    let shown = redactor.url(&session.vaulted().known(&url.to_string()));
    {
        let mut state = lock(&session.state);
        state.link = Some(Link {
            handle: handle.clone(),
            url: opened.url,
        });
        let view = &mut state.view;
        view.state = SocketState::Open;
        view.protocol = opened.protocol;
        view.since = Some(now());
        view.url = Some(shown.clone());
        view.report = Some(opened.report);
        view.closed = None;
    }
    let row = format!("Connected to {shown}");
    session.note(row.clone());
    say(ctx, session, &redactor, &row);
    // The user gave up right as it connected.
    if let Some((code, reason)) = session.goodbye() {
        let _ = handle.close(code, reason).await;
    }
    session.tell(ctx);
    answer(first);
    let last = loop {
        match notices.recv().await {
            Some(Notice::Message { binary, data }) => {
                let kind = match binary {
                    true => PayloadKind::Hex,
                    false => guess(&data),
                };
                session
                    .log
                    .push(NewMessage::new(Side::Received, kind, data));
            }
            Some(Notice::Ping(_)) => session.heard_ping(ctx, now()),
            Some(Notice::Pong(data)) => {
                if !session.answered(&data) {
                    session.heard_ping(ctx, now());
                }
            }
            last => break last,
        }
    };
    let (closed, row) = ended(last);
    let again = match closed.by {
        SocketEnd::Lost => true,
        SocketEnd::Server => matches!(closed.code, Some(1001 | 1006 | 1011 | 1012 | 1013)),
        SocketEnd::App | SocketEnd::Fault | SocketEnd::TooBig => false,
    };
    session.drop_pings();
    session.note(row.clone());
    say(ctx, session, &redactor, &row);
    let reason = session.vaulted().known(&closed.reason).into_owned();
    let mut state = lock(&session.state);
    state.link = None;
    state.view.closed = Some(SocketClosed { reason, ..closed });
    again
}

/// A console line about the connection itself. Message content never goes here.
fn say(ctx: &Ctx, session: &Session, redactor: &Redactor, text: &str) {
    let body = ConsoleBody::Log {
        level: Level::Info,
        values: vec![Value::String(redactor.text(text).into_owned())],
        masked: None,
    };
    ctx.app.console().write(ctx, &session.name, None, body);
}

/// How the connection ended, and the line telling it.
fn ended(last: Option<Notice>) -> (SocketClosed, String) {
    let said = |code: Option<u16>, reason: &str| match code {
        None => String::new(),
        Some(code) if reason.is_empty() => format!(": {code}"),
        Some(code) => format!(": {code}, {reason}"),
    };
    let lost = |why: String| {
        let row = format!("Connection lost, {why}");
        (None, why, SocketEnd::Lost, row)
    };
    let (code, reason, by, row) = match last {
        Some(Notice::Closed { code, reason, by }) => {
            let (by, who) = match by {
                ClosedBy::App => (SocketEnd::App, "Disconnected"),
                ClosedBy::Server => (SocketEnd::Server, "The server closed"),
            };
            let row = format!("{who} the connection{}", said(code, &reason));
            (code, reason, by, row)
        }
        Some(Notice::Broken(why)) => {
            let row = format!("Disconnected: {why}");
            (None, why, SocketEnd::Fault, row)
        }
        Some(Notice::TooBig { size, max }) => {
            let why = format!(
                "A {} MB message is over the {} MB limit, so the connection was closed",
                megabytes(size),
                megabytes(max)
            );
            (None, why.clone(), SocketEnd::TooBig, why)
        }
        Some(Notice::Lost(why)) => lost(why),
        _ => lost("the server gave no reason".into()),
    };
    (SocketClosed { code, reason, by }, row)
}
