use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use s1post_core::{Exchange, Scopes, WireUrl};
use s1post_http::SendError;
use s1post_model::{FormContent, RequestDef, Settings, UrlDef};
use s1post_script::{
    CookieCall, CookieView, Host, HostError, LogLevel, Phase, RunCall, RunReply, SendReply,
    TestResult, VaultCall,
};
use serde_json::{Value, json};

use crate::{
    draft::Draft,
    event::{Event, ItemOutcome, ScriptFailure, Source, TestReport},
    item::{Finished, Turn},
    plan::{ItemInfo, find_next},
    session::Session,
    view,
};

/// Script gọi request, request đó lại có script gọi request khác: tối đa sâu chừng này.
const MAX_DEPTH: u32 = 10;

const PREVIEWING: &str = "đang xem trước nên script không gửi request";

/// Làm thay cho script những việc script không tự làm được.
pub(crate) struct ScriptHost {
    session: Arc<Session>,
    item: Arc<ItemInfo>,
    phase: Phase,
    turn: Turn,
    nested: Mutex<Nested>,
}

/// Kết quả của các request mà script gọi bằng `pm.execution.runRequest`. Chúng được tính cho
/// request đang chạy script.
#[derive(Default)]
pub(crate) struct Nested {
    pub tests: Vec<TestReport>,
    pub script_errors: Vec<ScriptFailure>,
}

impl ScriptHost {
    pub fn new(session: &Arc<Session>, item: &Arc<ItemInfo>, phase: Phase, turn: Turn) -> Self {
        Self {
            session: session.clone(),
            item: item.clone(),
            phase,
            turn,
            nested: Mutex::default(),
        }
    }

    pub fn take_nested(&self) -> Nested {
        std::mem::take(&mut *self.nested.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn reply(&self, exchange: &Exchange) -> SendReply {
        let url = &exchange.last().request.url;
        view::reply(exchange, self.session.tools.jar().matching(url))
    }

    async fn run_nested(&self, call: &RunCall) -> Result<Finished, HostError> {
        if self.turn.depth >= MAX_DEPTH {
            return Err(plain(format!("runRequest lồng nhau quá {MAX_DEPTH} tầng")));
        }
        let steps = &self.session.steps;
        let all: Vec<usize> = (0..steps.len()).collect();
        let at = find_next(steps, &all, &call.name_or_id)
            .ok_or_else(|| plain(format!("không có request nào tên \"{}\"", call.name_or_id)))?;
        let mut scopes = call.scopes.clone();
        for (key, value) in &call.variables {
            scopes.local.set(key, value.clone());
        }
        let turn = Turn {
            depth: self.turn.depth + 1,
            attempt: 1,
            ..self.turn
        };
        Ok(Box::pin(self.session.perform(&steps[at], turn, scopes)).await)
    }

    fn warn(&self, text: &str) {
        self.session.emit(Event::Warning {
            item: Some(self.item.clone()),
            text: text.to_owned(),
        });
    }

    /// File trong request do script tạo ra bị bỏ, vì script không được quyền đọc file.
    fn without_files(&self, def: &mut RequestDef) {
        let Some(body) = &mut def.body else { return };
        let before = body.formdata.len();
        body.formdata
            .retain(|part| !matches!(part.content, FormContent::Files(_)));
        let had_file = body.file.take().is_some();
        if had_file || body.formdata.len() != before {
            self.warn("script không được gửi file, phần file đã bị bỏ");
        }
    }
}

#[async_trait]
impl Host for ScriptHost {
    fn console(&self, level: LogLevel, values: Vec<Value>) {
        self.session.emit(Event::Console {
            item: self.item.clone(),
            level,
            values,
        });
    }

    fn test(&self, result: &TestResult) {
        self.session.emit(Event::Test {
            item: self.item.clone(),
            phase: self.phase,
            result: result.clone(),
        });
    }

    /// Không thay biến và không nhận auth của collection, giống Postman.
    async fn send_request(&self, request: Value) -> Result<SendReply, HostError> {
        if self.session.preview {
            return Err(plain(PREVIEWING));
        }
        let mut def = RequestDef::from_value(&request).map_err(plain)?;
        self.without_files(&mut def);
        // GET từ script vẫn giữ body, khác với request thường.
        let keep_body = json!({"disableBodyPruning": true});
        let own = Settings(keep_body.as_object().cloned().unwrap_or_default());
        let settings = self.session.request_settings(&own);
        let draft = Draft::new(&def, &settings, &self.session.tools.config.files).map_err(plain)?;
        let signer = self
            .session
            .signer(def.auth.as_ref())
            .unwrap_or_else(|problem| {
                self.warn(&problem);
                None
            });
        let sent = self
            .session
            .deliver(&draft, signer, settings.send, &self.item, Source::Script)
            .await;
        match sent {
            Ok(exchange) => Ok(self.reply(&exchange)),
            Err(error) => Err(network(&error)),
        }
    }

    async fn run_request(&self, call: RunCall) -> RunReply {
        let report = match self.run_nested(&call).await {
            Ok(finished) => finished.report,
            Err(error) => {
                return RunReply {
                    reply: Err(error),
                    scopes: call.scopes,
                };
            }
        };
        let mut nested = self.nested.lock().unwrap_or_else(PoisonError::into_inner);
        nested.tests.extend(report.tests);
        nested.script_errors.extend(report.script_errors);
        drop(nested);
        RunReply {
            reply: match report.outcome {
                ItemOutcome::Skipped => Ok(None),
                ItemOutcome::Answered(exchange) => Ok(Some(self.reply(&exchange))),
                ItemOutcome::Failed(error) => Err(network(&error)),
                ItemOutcome::NotSent(reason) => Err(plain(reason)),
                ItemOutcome::Preview(_) => Err(plain(PREVIEWING)),
            },
            scopes: Scopes {
                // Biến local của request kia, gồm cả biến truyền riêng cho nó, không lọt ra ngoài.
                local: call.scopes.local,
                ..Arc::unwrap_or_clone(report.scopes)
            },
        }
    }

    async fn cookies(&self, call: CookieCall) -> Result<Vec<CookieView>, HostError> {
        let jar = self.session.tools.jar();
        let found = match call {
            CookieCall::Get { url, name } => {
                let mut found = jar.matching(&wire(&url)?);
                found.retain(|cookie| cookie.name == name);
                found
            }
            CookieCall::All { url } => jar.matching(&wire(&url)?),
            CookieCall::Set { url, cookie } => {
                vec![jar.set(&wire(&url)?, &set_cookie(&cookie)).map_err(plain)?]
            }
            CookieCall::Unset { url, name } => {
                jar.remove(&wire(&url)?, &name);
                vec![]
            }
            CookieCall::Clear { url } => {
                jar.clear(Some(&wire(&url)?));
                vec![]
            }
        };
        Ok(found.into_iter().map(view::cookie).collect())
    }

    async fn vault(&self, _call: VaultCall) -> Result<Option<String>, HostError> {
        Err(plain("pm.vault chưa dùng được khi chạy bằng dòng lệnh"))
    }
}

fn wire(url: &str) -> Result<WireUrl, HostError> {
    UrlDef::parse(url).to_wire(true).map_err(plain)
}

/// Viết cookie thành cú pháp của header `Set-Cookie`.
fn set_cookie(cookie: &CookieView) -> String {
    let mut text = format!("{}={}", cookie.name, cookie.value);
    let mut add = |name: &str, value: &str| {
        text.push_str("; ");
        text.push_str(name);
        if !value.is_empty() {
            text.push('=');
            text.push_str(value);
        }
    };
    if !cookie.host_only && !cookie.domain.is_empty() {
        add("Domain", &cookie.domain);
    }
    if !cookie.path.is_empty() {
        add("Path", &cookie.path);
    }
    if let Some(expires) = cookie.expires {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_secs() as i64);
        add("Max-Age", &(expires - now).to_string());
    }
    if cookie.secure {
        add("Secure", "");
    }
    if cookie.http_only {
        add("HttpOnly", "");
    }
    if let Some(same_site) = &cookie.same_site {
        add("SameSite", same_site);
    }
    text
}

fn plain(reason: impl ToString) -> HostError {
    HostError {
        code: None,
        message: reason.to_string(),
    }
}

fn network(error: &SendError) -> HostError {
    HostError {
        code: Some(error.error.code().to_owned()),
        message: error.to_string(),
    }
}
