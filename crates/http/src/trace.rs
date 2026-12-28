use std::{
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant, SystemTime},
};

use s1post_core::{Connection, CookieStore, Hop, RefusedCookie, Response, SentRequest, Timings};

use crate::{Observer, Progress, sink::BodySink};

/// What happened during the send, recorded step by step.
///
/// Lives outside the send future: on timeout the future is dropped midway, and the exchanges already made
/// are still there to report to the user.
pub(crate) struct Trace {
    state: Mutex<State>,
    cookies: Option<Arc<dyn CookieStore>>,
    observer: Option<Arc<dyn Observer>>,
}

struct State {
    done: Vec<Hop>,
    current: Option<Current>,
    /// The last time something progressed, to know how long the server has been silent.
    active: Instant,
}

pub(crate) struct Current {
    pub request: SentRequest,
    pub connection: Option<Connection>,
    pub dns: Option<Duration>,
    pub tcp: Option<Duration>,
    pub tls: Option<Duration>,
    pub send_from: Option<Instant>,
    pub sent: Option<Instant>,
    pub first_byte: Option<Instant>,
    /// Whether any byte arrived, 1xx responses included. Decides whether resending is allowed.
    pub heard: bool,
    /// The other side cut the connection, see `net::was_reset`.
    pub reset: bool,
    pub response: Option<Response>,
    pub sink: Option<BodySink>,
    pub refused_cookies: Vec<RefusedCookie>,
    pub warnings: Vec<String>,
    started_at: SystemTime,
    started: Instant,
}

impl Trace {
    /// `cookies` is where the cookies of responses are stored, `None` to store none.
    pub fn new(cookies: Option<Arc<dyn CookieStore>>) -> Self {
        let state = State {
            done: vec![],
            current: None,
            active: Instant::now(),
        };
        Self {
            state: Mutex::new(state),
            cookies,
            observer: None,
        }
    }

    pub fn watched_by(mut self, observer: Option<Arc<dyn Observer>>) -> Self {
        self.observer = observer;
        self
    }

    /// Starts opening a connection to this server.
    pub fn connect(&self, host: &str, port: u16) {
        let host = match host.contains(':') {
            true => format!("[{host}]"),
            false => host.to_owned(),
        };
        self.report(Progress::Connecting {
            to: format!("{host}:{port}"),
        });
    }

    /// Starts sending the request over an open connection.
    pub fn send(&self) {
        self.with(|c| c.send_from = Some(Instant::now()));
        self.report(Progress::Sending);
    }

    fn report(&self, progress: Progress) {
        if let Some(observer) = &self.observer {
            observer.on_progress(progress);
        }
    }

    pub fn begin(&self, request: SentRequest) {
        self.touch();
        self.lock().current = Some(Current {
            request,
            connection: None,
            dns: None,
            tcp: None,
            tls: None,
            send_from: None,
            sent: None,
            first_byte: None,
            heard: false,
            reset: false,
            response: None,
            sink: None,
            refused_cookies: vec![],
            warnings: vec![],
            started_at: SystemTime::now(),
            started: Instant::now(),
        });
    }

    /// Clears the traces of an attempt before resending on another connection. The start time stays.
    pub fn restart(&self) {
        self.with(|c| {
            (c.connection, c.response, c.sink) = (None, None, None);
            (c.dns, c.tcp, c.tls) = (None, None, None);
            (c.send_from, c.sent, c.first_byte) = (None, None, None);
            (c.heard, c.reset) = (false, false);
            c.request.body_bytes = 0;
        });
    }

    /// Only call after begin(); ignored before that.
    pub fn with<R: Default>(&self, change: impl FnOnce(&mut Current) -> R) -> R {
        self.lock().current.as_mut().map(change).unwrap_or_default()
    }

    /// Something just progressed: a connect step finished, or more data was sent or received.
    pub fn touch(&self) {
        self.lock().active = Instant::now();
    }

    pub fn last_active(&self) -> Instant {
        self.lock().active
    }

    /// Not a byte of the request has been sent, so the server never heard of it.
    pub fn is_connecting(&self) -> bool {
        self.with(|c| c.send_from.is_none())
    }

    /// The response headers arrived. Cookies take effect from now, even if the body is later cut off or
    /// stalls until the time runs out.
    pub fn answer(&self, response: Response, sink: BodySink) {
        let set = response.headers.get_all("Set-Cookie").map(str::to_owned);
        let set: Vec<String> = set.collect();
        let url = self.with(|c| {
            (c.response, c.sink) = (Some(response), Some(sink));
            Some(c.request.url.clone())
        });
        if let (Some(store), Some(url)) = (&self.cookies, url)
            && !set.is_empty()
        {
            let refused = store.store(&url, &set);
            self.with(|c| c.refused_cookies = refused);
        }
    }

    /// Attaches a notice to the exchange being sent, or the one just finished.
    pub fn warn(&self, text: String) {
        let mut state = self.lock();
        let State { done, current, .. } = &mut *state;
        let current = current.as_mut().map(|current| &mut current.warnings);
        if let Some(warnings) = current.or(done.last_mut().map(|hop| &mut hop.warnings)) {
            warnings.push(text);
        }
    }

    /// Closes the current exchange and returns a copy for deciding on a redirect.
    pub fn finish(&self) -> Option<Hop> {
        let mut state = self.lock();
        let hop = state.current.take()?.into_hop();
        state.done.push(hop.clone());
        Some(hop)
    }

    pub fn into_hops(self) -> Vec<Hop> {
        self.finish();
        let state = self.state.into_inner();
        state.unwrap_or_else(|broken| broken.into_inner()).done
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|broken| broken.into_inner())
    }
}

impl Current {
    fn into_hop(mut self) -> Hop {
        let timings = self.timings(Instant::now());
        let mut response = self.response;
        if let (Some(response), Some(sink)) = (&mut response, self.sink) {
            let outcome = sink.finish();
            response.body = outcome.body;
            response.body_bytes = outcome.received;
            response.decode_error = outcome.decode_error;
            self.warnings.extend(outcome.warning);
        }
        Hop {
            request: self.request,
            response,
            timings,
            connection: self.connection,
            refused_cookies: self.refused_cookies,
            warnings: self.warnings,
        }
    }

    fn timings(&self, end: Instant) -> Timings {
        let from = self.send_from.unwrap_or(end);
        let first = self.first_byte.unwrap_or(end);
        // The server may answer while the body is still being sent; there is no waiting time then.
        let sent = self.sent.unwrap_or(first).min(first);
        Timings {
            started_at: self.started_at,
            dns: self.dns,
            tcp: self.tcp,
            tls: self.tls,
            send: sent.saturating_duration_since(from),
            wait: first.saturating_duration_since(sent),
            download: end.saturating_duration_since(first),
            total: end.saturating_duration_since(self.started),
        }
    }
}
