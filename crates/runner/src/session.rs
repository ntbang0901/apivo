use std::{
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
    time::SystemTime,
};

use s1post_auth::{SignContext, Signer, Verdict, load_aws_profile};
use s1post_cookies::Jar;
use s1post_core::{Auth, Header, Request};
use s1post_http::{Client, ConnectionUse, Guard, SendOptions};
use s1post_model::Settings;
use s1post_script::{Engine, Environment};

use crate::{
    draft::{Draft, Identity},
    event::{Delivery, Event, Listener, Reveal, Source, hops},
    logins::Logins,
    options::{Limits, RunnerConfig},
    plan::{ItemInfo, Step},
    random,
    reminders::Reminders,
    settings::RequestSettings,
    vault::{Carried, HostGuard, Released, Vault, VaultSecret},
};

/// Số lần ký rồi gửi lại nhiều nhất cho một request.
const MAX_REPLAYS: u32 = 3;

/// Những thứ dùng chung cho mọi lần chạy của một `Runner`.
pub(crate) struct Tools {
    pub config: RunnerConfig,
    pub client: Client,
    pub engine: Engine,
    pins: AtomicU64,
}

impl Tools {
    pub fn new(config: RunnerConfig, client: Client, engine: Engine) -> Self {
        Self {
            config,
            client,
            engine,
            pins: AtomicU64::new(1),
        }
    }

    pub fn jar(&self) -> &Jar {
        &self.config.jar
    }
}

/// Request đã ký và đủ header.
pub(crate) struct Sealed {
    pub request: Request,
    /// Vì sao không ký được.
    pub problem: Option<String>,
    /// Tên viết thường của các header do bước ký thêm hoặc sửa.
    signed: Vec<String>,
}

fn added(before: &Request, after: &Request) -> Vec<String> {
    let is_new = |header: &&Header| !before.headers.iter().any(|old| old == *header);
    let new = after.headers.iter().filter(is_new);
    new.map(|header| header.name.to_lowercase()).collect()
}

/// Một lần chạy đang diễn ra.
pub(crate) struct Session {
    pub tools: Arc<Tools>,
    /// Môi trường JavaScript chung cho mọi script của lần chạy này.
    pub scripts: Environment,
    /// Mọi request của collection, kể cả request không được chọn, vì script gọi được chúng.
    pub steps: Vec<Step>,
    pub limits: Limits,
    /// Cài đặt gửi của lần chạy, thua cài đặt trong collection.
    pub settings: Settings,
    pub require_variables: bool,
    pub stop_on_failure: bool,
    pub stop_on_error: bool,
    pub preview: bool,
    pub vault: Option<Arc<dyn Vault>>,
    pub released: Arc<Released>,
    pub listener: Arc<dyn Listener>,
    pub reminders: Reminders,
    pub logins: Logins,
    /// Lời nhắc của request đang chạy, kể cả lời nhắc phát sinh ở request do script của nó gọi.
    pub warnings: Mutex<Vec<String>>,
}

impl Session {
    /// Lần chạy có dừng ở request đang gặp những chỗ hỏng này không.
    pub fn stops_at(&self, has_error: bool, has_failed_test: bool) -> bool {
        self.stop_on_failure && (has_error || has_failed_test) || self.stop_on_error && has_error
    }

    pub fn emit(&self, event: Event) {
        self.listener.on(&event);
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

    /// Một giá trị vừa ra khỏi két: từ đây phải che và phải canh.
    pub fn release(&self, secret: &VaultSecret) {
        self.listener.reveal(Reveal::Secret(&secret.value));
        self.released.add(secret);
    }

    /// Một mục trong két để đặt vào request. Trong lúc chờ người dùng mở khóa, script đang gọi
    /// request này không bị tính giờ.
    pub async fn secret(&self, name: &str) -> Result<Option<VaultSecret>, String> {
        let Some(vault) = &self.vault else {
            return Ok(None);
        };
        let _hold = self.scripts.hold();
        let secret = vault.secret(name).await?;
        if let Some(secret) = &secret {
            self.release(secret);
        }
        Ok(secret)
    }

    /// Ký rồi thêm header tự sinh. Không ký được thì vẫn trả request, kèm lý do.
    pub fn seal(&self, draft: &Draft, signer: Option<&mut Signer>) -> Sealed {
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
        let signed = added(&draft.unsigned(), &request);
        let identity = Identity {
            user_agent: self.tools.config.user_agent.clone(),
            request_id_header: self.tools.config.request_id_header.clone(),
        };
        draft.finish(&mut request, &identity);
        Sealed {
            request,
            problem,
            signed,
        }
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
        carried: &[Carried],
    ) -> Delivery {
        if signer.as_ref().is_some_and(Signer::needs_pinned_connection) {
            let pin = self.tools.pins.fetch_add(1, Ordering::Relaxed);
            options.connection = ConnectionUse::Pinned(pin);
        }
        let mut replays = 0;
        loop {
            let Sealed {
                request,
                problem,
                signed,
            } = self.seal(draft, signer.as_mut());
            options.guard = self.vault.is_some().then(|| {
                Arc::new(HostGuard {
                    released: self.released.clone(),
                    carried: carried.to_vec(),
                    signed,
                }) as Arc<dyn Guard>
            });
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
