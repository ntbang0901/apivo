use std::{
    ops::Deref,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicU32, AtomicU64, Ordering},
    },
    time::SystemTime,
};

use s1post_auth::{SignContext, Signer, Verdict, load_aws_profile};
use s1post_cookies::Jar;
use s1post_core::{Auth, Request};
use s1post_http::{Client, ConnectionUse, SendOptions};
use s1post_model::Settings;
use s1post_script::{Engine, Environment};

use crate::{
    draft::{Draft, Identity},
    event::{Delivery, Event, ItemReport, Lane, Listener, Reveal, Source, hops},
    logins::Logins,
    options::{Limits, RunnerConfig},
    plan::{ItemInfo, Step},
    random,
    reminders::Reminders,
    settings::RequestSettings,
};

/// Số lần ký rồi gửi lại nhiều nhất cho một request.
const MAX_REPLAYS: u32 = 3;

/// Những thứ dùng chung cho mọi lần chạy của một `Runner`.
pub(crate) struct Tools {
    pub config: RunnerConfig,
    pub client: Client,
    pub engine: Arc<Engine>,
    pins: AtomicU64,
}

impl Tools {
    pub fn new(config: RunnerConfig, client: Client, engine: Engine) -> Self {
        Self {
            config,
            client,
            engine: Arc::new(engine),
            pins: AtomicU64::new(1),
        }
    }

    pub fn jar(&self) -> &Jar {
        &self.config.jar
    }

    /// Mọi thứ như cũ trừ kho cookie, là một bản chép của kho hiện tại.
    pub fn with_own_jar(&self) -> Self {
        let jar = Jar::from_json(&self.jar().to_json().to_string()).unwrap_or_default();
        let jar = Arc::new(jar);
        Self {
            client: self.client.with_cookies(jar.clone()),
            config: RunnerConfig {
                jar,
                ..self.config.clone()
            },
            engine: self.engine.clone(),
            pins: AtomicU64::new(1),
        }
    }
}

/// Một lần chạy đang diễn ra.
pub(crate) struct Session {
    pub tools: Arc<Tools>,
    /// Môi trường JavaScript chung cho mọi script của lần chạy này.
    pub scripts: Environment,
    /// Mọi request của collection, kể cả request không được chọn, vì script gọi được chúng.
    pub steps: Arc<Vec<Step>>,
    pub limits: Limits,
    /// Cài đặt gửi của lần chạy, thua cài đặt trong collection.
    pub settings: Settings,
    pub require_variables: bool,
    pub stop_on_failure: bool,
    pub stop_on_error: bool,
    pub preview: bool,
    pub listener: Arc<dyn Listener>,
    pub reminders: Arc<Reminders>,
    pub logins: Arc<Logins>,
    /// Vòng đang chạy.
    pub iteration: AtomicU32,
    /// Xem [`Lane::beside`].
    pub beside: Option<usize>,
    /// Lời nhắc của request đang chạy, kể cả lời nhắc phát sinh ở request do script của nó gọi.
    pub warnings: Mutex<Vec<String>>,
}

/// Phiên của người mở ra nó. Bỏ cái này thì môi trường script đóng lại, dù hàm còn sót trong đó vẫn giữ
/// ngược về phiên.
pub(crate) struct Opened(Arc<Session>);

impl Deref for Opened {
    type Target = Arc<Session>;

    fn deref(&self) -> &Arc<Session> {
        &self.0
    }
}

impl Drop for Opened {
    fn drop(&mut self) {
        self.0.scripts.close();
    }
}

impl Session {
    pub fn open(self) -> Opened {
        Opened(Arc::new(self))
    }

    /// Lần chạy có dừng ở request đang gặp những chỗ hỏng này không.
    pub fn stops_at(&self, has_error: bool, has_failed_test: bool) -> bool {
        self.stop_on_failure && (has_error || has_failed_test) || self.stop_on_error && has_error
    }

    pub fn should_stop(&self, report: &ItemReport) -> bool {
        let failed_test = report.failed_tests().next().is_some();
        self.stops_at(report.has_error(), failed_test)
    }

    pub fn emit(&self, event: Event) {
        let lane = Lane {
            iteration: self.iteration.load(Ordering::Relaxed),
            beside: self.beside,
        };
        self.listener.on_lane(lane, &event);
    }

    /// Phiên riêng cho một phần chạy cùng lúc với phần khác: script và lời nhắc không lẫn vào nhau.
    pub fn fork(&self, tools: &Arc<Tools>, iteration: u32, beside: Option<usize>) -> Opened {
        let own = Self {
            tools: tools.clone(),
            scripts: tools.engine.environment(),
            steps: self.steps.clone(),
            limits: self.limits,
            settings: self.settings.clone(),
            require_variables: self.require_variables,
            stop_on_failure: self.stop_on_failure,
            stop_on_error: self.stop_on_error,
            preview: self.preview,
            listener: self.listener.clone(),
            reminders: self.reminders.clone(),
            logins: self.logins.clone(),
            iteration: AtomicU32::new(iteration),
            beside,
            warnings: Mutex::default(),
        };
        own.open()
    }

    pub fn request_settings(&self, own: &Settings) -> RequestSettings {
        let config = &self.tools.config;
        let base = SendOptions {
            timeout: self.limits.request,
            max_body: config.max_body,
            max_headers: config.max_headers,
            ..SendOptions::default()
        };
        RequestSettings::read(&own.over(&self.settings), base)
    }

    /// Ký rồi thêm header tự sinh. Không ký được thì vẫn trả request, kèm lý do.
    pub fn seal(&self, draft: &Draft, signer: Option<&mut Signer>) -> (Request, Option<String>) {
        let mut request = draft.unsigned();
        let context = SignContext {
            now: SystemTime::now(),
            nonce: &random::text,
        };
        let problem = signer
            .and_then(|signer| signer.sign(&mut request, &context).err())
            .map(|error| format!("không ký được request: {error}"));
        if problem.is_some() {
            // Ký dở dang có thể để lại header sai.
            request = draft.unsigned();
        }
        let identity = Identity {
            user_agent: self.tools.config.user_agent.clone(),
            request_id_header: self.tools.config.request_id_header.clone(),
        };
        draft.finish(&mut request, &identity);
        (request, problem)
    }

    pub fn signer(&self, auth: Option<&Auth>) -> Result<Option<Signer>, String> {
        let Some(auth) = auth else { return Ok(None) };
        let auth = self.with_aws_profile(auth.clone())?;
        self.listener.reveal(Reveal::Login(&auth));
        Signer::new(&auth)
            .map(Some)
            .map_err(|error| format!("xác thực kiểu {} không dùng được: {error}", auth.kind))
    }

    fn with_aws_profile(&self, mut auth: Auth) -> Result<Auth, String> {
        let blank = |auth: &Auth, key: &str| auth.text(key).is_none_or(|text| text.is_empty());
        let source = self.tools.config.aws.as_ref();
        let Some(source) = source.filter(|_| auth.kind == "awsv4" && blank(&auth, "accessKey"))
        else {
            return Ok(auth);
        };
        let profile = load_aws_profile(&source.directory, &source.profile)
            .map_err(|error| format!("không đọc được AWS profile {}: {error}", source.profile))?;
        auth = auth
            .with("accessKey", profile.access_key)
            .with("secretKey", profile.secret_key);
        if let Some(token) = profile.session_token {
            auth = auth.with("sessionToken", token);
        }
        if let Some(region) = profile.region.filter(|_| blank(&auth, "region")) {
            auth = auth.with("region", region);
        }
        Ok(auth)
    }

    /// Gửi, và ký rồi gửi lại khi server đòi (Digest, NTLM).
    ///
    /// Lỗi ký không chặn việc gửi, giống Postman: server sẽ trả lời 401 và người dùng thấy lời nhắc.
    pub async fn deliver(
        &self,
        draft: &Draft,
        mut signer: Option<Signer>,
        mut options: SendOptions,
        item: &Arc<ItemInfo>,
        source: Source,
    ) -> Delivery {
        if signer.as_ref().is_some_and(Signer::needs_pinned_connection) {
            let pin = self.tools.pins.fetch_add(1, Ordering::Relaxed);
            options.connection = ConnectionUse::Pinned(pin);
        }
        let mut replays = 0;
        loop {
            let (request, problem) = self.seal(draft, signer.as_mut());
            if let Some(text) = problem {
                self.warn(item, text);
                signer = None;
            }
            let result = self.tools.client.send(request.clone(), &options).await;
            let result: Delivery = match result {
                Ok(exchange) => Ok(Arc::new(exchange)),
                Err(error) => Err(Arc::from(error)),
            };
            let resend =
                replays < MAX_REPLAYS && self.wants_resend(&request, &result, &mut signer, item);
            self.emit(Event::Traffic {
                item: item.clone(),
                source: if resend { Source::Login } else { source },
                result: result.clone(),
            });
            for text in self.reminders.about(&hops(&result), SystemTime::now()) {
                self.warn(item, text);
            }
            if let Ok(exchange) = &result
                && let Some(reason) = &exchange.response().decode_error
            {
                let text = "không giải nén được body, giữ nguyên dữ liệu nhận được";
                self.warn(item, format!("{text}: {reason}"));
            }
            if !resend {
                return result;
            }
            if let Some(sent) = hops(&result).first() {
                options.header_order = draft.order_after(&sent.request.headers);
            }
            replays += 1;
        }
    }

    fn wants_resend(
        &self,
        request: &Request,
        result: &Delivery,
        signer: &mut Option<Signer>,
        item: &Arc<ItemInfo>,
    ) -> bool {
        let (Some(signer), Ok(exchange)) = (signer, result) else {
            return false;
        };
        let last = &exchange.last().request;
        let is_redirected = exchange.hops().count() > 1;
        if is_redirected {
            // 401 này là của trang đích, còn lượt mang chữ ký thì server đã nhận.
            if signer.has_answered() {
                return false;
            }
            if !request.url.same_origin(&last.url) {
                signer.stop_sharing();
            }
        }
        match signer.review(request, exchange.response()) {
            Ok(Verdict::Done) => return false,
            Ok(Verdict::Resend) => {}
            Err(error) => {
                self.warn(item, format!("không đăng nhập được: {error}"));
                return false;
            }
        }
        // Redirect giữ method (307, 308) nghĩa là chưa ai xử lý request.
        let method = &request.method;
        let creates = ["POST", "PATCH"].contains(&&*method.to_ascii_uppercase());
        let is_accepted = is_redirected && creates && last.method != *method;
        if is_accepted {
            let text = format!(
                "trang đích của redirect đòi đăng nhập, nhưng {method} đã được server nhận nên không gửi lại {method}, để khỏi tạo dữ liệu hai lần"
            );
            self.warn(item, text);
        }
        !is_accepted
    }

    /// Báo ngay cho người đang xem, và giữ lại để đưa vào kết quả của request.
    pub fn warn(&self, item: &Arc<ItemInfo>, text: String) {
        self.emit(Event::Warning {
            item: Some(item.clone()),
            text: text.clone(),
        });
        let mut warnings = self.warnings.lock().unwrap_or_else(PoisonError::into_inner);
        if !warnings.contains(&text) {
            warnings.push(text);
        }
    }

    pub fn take_warnings(&self) -> Vec<String> {
        std::mem::take(&mut *self.warnings.lock().unwrap_or_else(PoisonError::into_inner))
    }
}
