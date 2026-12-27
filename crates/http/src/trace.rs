use std::{
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant, SystemTime},
};

use s1post_core::{Connection, CookieStore, Hop, RefusedCookie, Response, SentRequest, Timings};

use crate::{Observer, Progress, sink::BodySink};

/// Những gì đã xảy ra trong lần gửi, ghi dần từng bước.
///
/// Nằm ngoài future gửi: khi quá giờ, future bị bỏ giữa chừng mà các lượt đã đi vẫn còn để
/// báo cho người dùng.
pub(crate) struct Trace {
    state: Mutex<State>,
    cookies: Option<Arc<dyn CookieStore>>,
    observer: Option<Arc<dyn Observer>>,
}

struct State {
    done: Vec<Hop>,
    current: Option<Current>,
    /// Lần cuối có gì đó tiến triển, để biết server đã im lặng bao lâu.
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
    /// Đã nhận byte nào chưa, kể cả response 1xx. Quyết định có được gửi lại hay không.
    pub heard: bool,
    /// Phía kia đã cắt ngang kết nối, xem `net::was_reset`.
    pub reset: bool,
    pub response: Option<Response>,
    pub sink: Option<BodySink>,
    pub refused_cookies: Vec<RefusedCookie>,
    pub warnings: Vec<String>,
    started_at: SystemTime,
    started: Instant,
}

impl Trace {
    /// `cookies` là nơi cất cookie của các response, `None` là không cất.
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

    /// Bắt đầu mở kết nối tới nơi này.
    pub fn connect(&self, host: &str, port: u16) {
        let host = match host.contains(':') {
            true => format!("[{host}]"),
            false => host.to_owned(),
        };
        self.report(Progress::Connecting {
            to: format!("{host}:{port}"),
        });
    }

    /// Bắt đầu gửi request trên kết nối đã có.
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

    /// Xóa dấu vết của lần thử trước khi gửi lại trên kết nối khác. Mốc bắt đầu giữ nguyên.
    pub fn restart(&self) {
        self.with(|c| {
            (c.connection, c.response, c.sink) = (None, None, None);
            (c.dns, c.tcp, c.tls) = (None, None, None);
            (c.send_from, c.sent, c.first_byte) = (None, None, None);
            (c.heard, c.reset) = (false, false);
            c.request.body_bytes = 0;
        });
    }

    /// Chỉ gọi sau begin(); trước đó thì bỏ qua.
    pub fn with<R: Default>(&self, change: impl FnOnce(&mut Current) -> R) -> R {
        self.lock().current.as_mut().map(change).unwrap_or_default()
    }

    /// Vừa có tiến triển: nối xong một bước, gửi hoặc nhận thêm được dữ liệu.
    pub fn touch(&self) {
        self.lock().active = Instant::now();
    }

    pub fn last_active(&self) -> Instant {
        self.lock().active
    }

    /// Chưa gửi được byte nào của request, nên server chưa hề biết tới nó.
    pub fn is_connecting(&self) -> bool {
        self.with(|c| c.send_from.is_none())
    }

    /// Header của response đã về. Cookie có hiệu lực từ lúc này, dù body sau đó bị đứt hay treo
    /// tới hết giờ.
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

    /// Gắn lời báo vào lượt đang gửi, hoặc lượt vừa xong.
    pub fn warn(&self, text: String) {
        let mut state = self.lock();
        let State { done, current, .. } = &mut *state;
        let current = current.as_mut().map(|current| &mut current.warnings);
        if let Some(warnings) = current.or(done.last_mut().map(|hop| &mut hop.warnings)) {
            warnings.push(text);
        }
    }

    /// Chốt lượt hiện tại và trả về bản sao để xét redirect.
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
        // Server có thể trả lời khi body còn đang gửi, lúc đó không có thời gian chờ.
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
