use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Instant,
};

use async_trait::async_trait;
use s1post_cookies::Cookie;
use s1post_core::{Exchange, Scopes, Variable, WireUrl};
use s1post_model::{Encoding, FormContent, RequestDef, Settings, UrlDef};
use s1post_script::{
    CookieCall, CookieView, DatasetCall, Host, HostError, LogLevel, Phase, RunCall, RunReply,
    SendReply, TestResult, VaultCall,
};
use serde_json::{Value, json};

use crate::{
    comments::strip_json_comments,
    draft::Draft,
    event::{
        Event, ItemOutcome, QueryReport, Reveal, ScriptFailure, SendFailure, Source, TestReport,
    },
    item::{Finished, Turn},
    node_error,
    plan::{ItemInfo, StepScript, find_next},
    session::Session,
    tokens::Caller,
    vault::{LoginSecrets, VaultAsker},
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
    owner: String,
    source: Arc<str>,
    turn: Turn,
    done: Mutex<Done>,
}

/// Những gì script đã nhờ gửi. Chúng được tính cho request đang chạy script.
#[derive(Default)]
pub(crate) struct Done {
    /// Hai phần này là của các request gọi bằng `pm.execution.runRequest`.
    pub tests: Vec<TestReport>,
    pub script_errors: Vec<ScriptFailure>,
    pub requests: u32,
    pub send_failures: Vec<SendFailure>,
}

impl ScriptHost {
    pub fn new(
        session: &Arc<Session>,
        item: &Arc<ItemInfo>,
        script: &StepScript,
        turn: Turn,
    ) -> Self {
        Self {
            session: session.clone(),
            item: item.clone(),
            phase: script.phase,
            owner: script.owner.clone(),
            source: script.source.clone(),
            turn,
            done: Mutex::default(),
        }
    }

    pub fn take_done(&self) -> Done {
        std::mem::take(&mut *self.done())
    }

    fn done(&self) -> MutexGuard<'_, Done> {
        self.done.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `code` là `None` khi request sai nên không gửi.
    fn send_failed(&self, def: &RequestDef, code: Option<&'static str>, reason: String) {
        self.done().send_failures.push(SendFailure {
            phase: self.phase,
            request: format!("{} {}", def.method, def.url.text()),
            code,
            reason,
        });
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
        self.session.listener.reveal(Reveal::Scopes(&scopes));
        let step = &steps[at];
        let turn = self.turn.inside(&step.info);
        Ok(Box::pin(self.session.perform(step, turn, scopes)).await)
    }

    fn warn(&self, text: &str) {
        self.session.warn(&self.item, text.to_owned());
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

    fn named(&self, name: &str) -> Option<String> {
        self.session.names.get(name).cloned()
    }

    fn variable_set(&self, variable: Variable) {
        self.session.listener.reveal(Reveal::Variable(&variable));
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
        strip_json_comments(&mut def);
        // GET từ script vẫn giữ body, khác với request thường.
        let keep_body = json!({"disableBodyPruning": true});
        let own = Settings(keep_body.as_object().cloned().unwrap_or_default());
        let settings = self.session.request_settings(&own);
        self.done().requests += 1;
        let draft = Draft::new(&def, &settings, &self.session.tools.config.files);
        let draft = draft.map_err(|error| {
            self.warn(&format!("script không gửi được request: {error}"));
            self.send_failed(&def, None, error.to_string());
            node_error::from_url(&def).unwrap_or_else(|| plain(error))
        })?;
        let caller = Caller {
            item: &self.item,
            turn: &self.turn,
            options: &settings.send,
            inherits: false,
            // Script đưa giá trị thẳng vào đây chứ không qua mẫu, nên chỉ có cách tìm theo chữ.
            secrets: &LoginSecrets::default(),
        };
        // Script tự gửi request thì không có phạm vi biến để request đăng nhập ghi vào.
        let mut scopes = Scopes::default();
        let authorizing = self
            .session
            .authorize(def.auth.clone(), caller, &mut scopes);
        let auth = match authorizing.await {
            Ok(authorized) => authorized.auth,
            Err(error) => {
                self.send_failed(&def, None, error.to_string());
                return Err(plain(error));
            }
        };
        let signer = self
            .session
            .signer(auth.as_ref())
            .unwrap_or_else(|problem| {
                self.warn(&problem);
                None
            });
        let sent = self
            .session
            .deliver(
                &draft,
                signer,
                settings.send,
                &self.item,
                Source::Script,
                &[],
            )
            .await;
        match sent {
            Ok(exchange) => Ok(self.reply(&exchange)),
            Err(error) => {
                self.send_failed(&def, Some(error.error.code()), error.to_string());
                Err(node_error::from_send(&error))
            }
        }
    }

    async fn run_request(&self, call: RunCall) -> RunReply {
        let Finished { report, scopes, .. } = match self.run_nested(&call).await {
            Ok(finished) => finished,
            Err(error) => {
                return RunReply {
                    reply: Err(error),
                    scopes: call.scopes,
                };
            }
        };
        let mut done = self.done();
        done.tests.extend(report.tests);
        done.script_errors.extend(report.script_errors);
        done.requests += report.script_requests;
        done.send_failures.extend(report.send_failures);
        drop(done);
        RunReply {
            reply: match report.outcome {
                ItemOutcome::Skipped | ItemOutcome::Called(_) => Ok(None),
                ItemOutcome::Answered(exchange) => Ok(Some(self.reply(&exchange))),
                ItemOutcome::Failed(error) => Err(node_error::from_send(&error)),
                ItemOutcome::NotSent(reason) => Err(plain(reason)),
                ItemOutcome::Preview { .. } => Err(plain(PREVIEWING)),
            },
            scopes: Scopes {
                // Biến local của request kia, gồm cả biến truyền riêng cho nó, không lọt ra ngoài.
                local: call.scopes.local,
                ..scopes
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
            CookieCall::Set { url, cookie: view } => {
                vec![jar.put(&wire(&url)?, cookie(view)).map_err(plain)?]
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

    async fn dataset(&self, call: DatasetCall) -> Result<Value, HostError> {
        let Some(datasets) = &self.session.datasets else {
            return Err(plain("ở đây không có dataset nào cho pm.datasets dùng"));
        };
        match call {
            DatasetCall::Open(query) => {
                if self.session.preview {
                    return Err(plain("đang xem trước nên script không hỏi dataset"));
                }
                let _hold = self.session.scripts.hold();
                let started = Instant::now();
                let opened = datasets.open(*query).await;
                self.session.emit(Event::Query {
                    item: self.item.clone(),
                    query: Arc::new(QueryReport {
                        dataset: opened.dataset,
                        source: opened.source,
                        sql: opened.sql,
                        rows: opened.result.as_ref().ok().map(|cursor| cursor.rows),
                        elapsed: started.elapsed(),
                        error: opened.result.as_ref().err().cloned(),
                    }),
                });
                let cursor = opened.result.map_err(plain)?;
                Ok(json!({
                    "cursor": cursor.id,
                    "columns": cursor.columns,
                    "rows": cursor.first.rows,
                    "done": cursor.first.done,
                }))
            }
            DatasetCall::Next { cursor } => {
                let _hold = self.session.scripts.hold();
                let batch = datasets.next(cursor).await.map_err(plain)?;
                Ok(json!({ "rows": batch.rows, "done": batch.done }))
            }
            DatasetCall::Close { cursor } => {
                datasets.close(cursor);
                Ok(Value::Null)
            }
        }
    }

    async fn vault(&self, call: VaultCall) -> Result<Option<String>, HostError> {
        if self.session.preview {
            return Err(plain("đang xem trước nên script không dùng được két"));
        }
        let Some(vault) = &self.session.vault else {
            return Err(plain("ở đây không có két nào cho pm.vault dùng"));
        };
        if let VaultCall::Set { value, .. } = &call {
            self.session.listener.reveal(Reveal::Secret(value));
        }
        let is_read = matches!(call, VaultCall::Get { .. });
        let asker = VaultAsker {
            item: self.item.clone(),
            phase: self.phase,
            owner: self.owner.clone(),
            source: self.source.clone(),
        };
        let _hold = self.session.scripts.hold();
        let secret = vault.script(&asker, call).await.map_err(plain)?;
        // Giá trị vừa đặt cũng phải canh, vì script vẫn đang cầm nó.
        if let Some(secret) = &secret {
            self.session.release(secret);
        }
        Ok(secret.filter(|_| is_read).map(|secret| secret.value))
    }
}

fn wire(url: &str) -> Result<WireUrl, HostError> {
    UrlDef::parse(url)
        .to_wire(Encoding::Standard)
        .map_err(plain)
}

fn cookie(view: CookieView) -> Cookie {
    Cookie {
        name: view.name,
        value: view.value,
        domain: view.domain,
        host_only: view.host_only,
        path: view.path,
        expires: view.expires,
        max_age: view.max_age,
        secure: view.secure,
        http_only: view.http_only,
        same_site: view.same_site,
        created: 0,
    }
}

fn plain(reason: impl ToString) -> HostError {
    HostError {
        message: reason.to_string(),
        ..HostError::default()
    }
}
