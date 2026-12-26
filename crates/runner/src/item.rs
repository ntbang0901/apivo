use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    mem,
    sync::Arc,
    time::{Instant, SystemTime},
};

use s1post_auth::Signer;
use s1post_core::{Auth, Request, Scopes, WireUrl};
use s1post_dynamic::expression::ResponseRef;
use s1post_model::RequestDef;
use s1post_script::{
    Context, CookieView, NextRequest, Outcome, Phase, ResponseView, Script, TestStatus, Visualizer,
};
use serde_json::Value;

use crate::{
    draft::{Draft, sends_body},
    event::{
        Delivery, ItemOutcome, ItemReport, Reveal, ScriptCount, ScriptFailure, SendFailure, Source,
        TestReport, hops,
    },
    host::ScriptHost,
    plan::{ItemInfo, Step, StepScript},
    saved::Errand,
    session::Session,
    settings::RequestSettings,
    tokens::{Authorized, Caller, Lease},
    variables::{Filled, Variables},
    view,
};

/// Request này đang chạy ở vòng nào, lần thử thứ mấy.
#[derive(Clone, Debug)]
pub(crate) struct Turn {
    pub position: usize,
    pub iteration: u32,
    pub iteration_count: u32,
    pub attempt: u32,
    /// Lớn hơn 0 khi request này được gửi kèm cho request khác.
    pub depth: u32,
    /// Vì sao phải gửi. Chính request này đứng cuối `waiting`.
    pub errand: Errand,
}

impl Turn {
    /// Lượt của một request mà request đang chạy phải chờ.
    pub fn inside(&self, item: &ItemInfo) -> Self {
        Self {
            depth: self.depth + 1,
            attempt: 1,
            errand: self.errand.clone().with(&item.id),
            ..self.clone()
        }
    }

    fn source(&self) -> Source {
        match self.depth {
            _ if self.errand.for_token => Source::Token,
            0 => Source::Request,
            _ => Source::Nested,
        }
    }
}

pub(crate) struct Finished {
    pub report: ItemReport,
    /// Biến sau khi mọi script của request này chạy xong. Không để trong `report`, vì báo cáo giữ
    /// mọi `report` tới cuối lần chạy.
    pub scopes: Scopes,
    pub next: Option<NextRequest>,
}

impl Session {
    /// Chạy trọn một request: script trước, thay biến, ký, gửi, script sau.
    pub async fn perform(self: &Arc<Self>, step: &Step, turn: Turn, scopes: Scopes) -> Finished {
        let started_at = SystemTime::now();
        let clock = Instant::now();
        let (position, iteration, attempt) = (turn.position, turn.iteration, turn.attempt);
        let mut work = Work {
            session: self,
            step,
            turn: turn.clone(),
            scopes,
            request: view::request(&step.request, None),
            next: None,
            tests: vec![],
            scripts: ScriptCount::default(),
            script_errors: vec![],
            script_requests: 0,
            send_failures: vec![],
            visualizer: None,
        };
        let outcome = work.go().await;
        Finished {
            next: work.next,
            report: ItemReport {
                item: step.info.clone(),
                position,
                iteration,
                attempt,
                started_at,
                elapsed: clock.elapsed(),
                request: work.request,
                outcome,
                tests: work.tests,
                scripts: work.scripts,
                script_errors: work.script_errors,
                script_requests: work.script_requests,
                send_failures: work.send_failures,
                visualizer: work.visualizer,
                // Request ở ngoài cùng nhận mọi lời nhắc khi nó xong, xem `Session::warnings`.
                warnings: vec![],
            },
            scopes: work.scopes,
        }
    }
}

struct Work<'a> {
    session: &'a Arc<Session>,
    step: &'a Step,
    turn: Turn,
    scopes: Scopes,
    /// Request dạng JSON v2.1, là thứ script đọc và sửa.
    request: Value,
    next: Option<NextRequest>,
    tests: Vec<TestReport>,
    scripts: ScriptCount,
    script_errors: Vec<ScriptFailure>,
    script_requests: u32,
    send_failures: Vec<SendFailure>,
    visualizer: Option<Visualizer>,
}

/// Làm gì sau một pha script.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Flow {
    Continue,
    /// Script gọi `pm.execution.skipRequest()`.
    Skip,
    /// Có chỗ hỏng trong lần chạy được yêu cầu dừng ngay khi hỏng.
    Stop,
}

/// Request đã sẵn sàng để ký và gửi.
struct Built {
    def: RequestDef,
    draft: Draft,
    signer: Option<Signer>,
    lease: Option<Lease>,
    inherits_auth: bool,
}

impl Work<'_> {
    async fn go(&mut self) -> ItemOutcome {
        let original = self.request.clone();
        let flow = self.run_scripts(Phase::PreRequest, None, vec![]).await;
        if flow == Flow::Skip {
            return ItemOutcome::Skipped;
        }
        // Request thường vẫn được gửi khi script trước hỏng, còn request do script gọi thì không,
        // giống Postman.
        let nested_failed = self.turn.depth > 0 && !self.script_errors.is_empty();
        if flow == Flow::Stop || nested_failed {
            self.warn("script chạy trước đã hỏng nên request không được gửi".to_owned());
            return ItemOutcome::Skipped;
        }
        let settings = self.session.request_settings(&self.step.settings);
        match self.build(&original, &settings).await {
            Ok(built) => self.send(built, settings).await,
            Err(reason) => {
                self.test_without_response(vec![]).await;
                ItemOutcome::NotSent(reason)
            }
        }
    }

    async fn build(
        &mut self,
        original: &Value,
        settings: &RequestSettings,
    ) -> Result<Built, String> {
        let mut def = self.edited_request(original)?;
        let inherits_auth = def.auth.is_none();
        if inherits_auth {
            def.auth.clone_from(&self.step.inherited_auth);
        }
        let def = self.resolve(&def, settings).await?;
        let files = &self.session.tools.config.files;
        let mut draft = Draft::new(&def, settings, files).map_err(|error| error.to_string())?;
        mem::take(&mut draft.notes)
            .into_iter()
            .for_each(|note| self.warn(note));
        let caller = Caller {
            item: &self.step.info,
            turn: &self.turn,
            options: &settings.send,
            inherits: inherits_auth,
        };
        let authorizing = self
            .session
            .authorize(def.auth.clone(), caller, &mut self.scopes);
        let Authorized { auth, lease } = authorizing.await.map_err(|error| error.to_string())?;
        let mut signer = self.signer(auth.as_ref());
        // Auth của riêng một request thì lần nào cũng bắt đầu lại, giống Postman.
        if inherits_auth {
            let origin = draft.unsigned().url.origin();
            let known = self.session.logins.at(&self.step.auth_owner, origin);
            signer = signer.map(|signer| signer.sharing(&known));
        }
        Ok(Built {
            def,
            draft,
            signer,
            lease,
            inherits_auth,
        })
    }

    fn signer(&self, auth: Option<&Auth>) -> Option<Signer> {
        let signer = self.session.signer(auth);
        signer.unwrap_or_else(|problem| {
            self.warn(problem);
            None
        })
    }

    async fn send(&mut self, built: Built, settings: RequestSettings) -> ItemOutcome {
        let Built {
            def,
            draft,
            mut signer,
            lease,
            inherits_auth,
        } = built;
        if self.session.preview {
            let (request, problem) = self.session.seal(&draft, signer.as_mut());
            problem.into_iter().for_each(|text| self.warn(text));
            self.request = view::request(&def, Some((&request.url, &request.headers)));
            return ItemOutcome::Preview {
                request: Box::new(request),
                unsigned: Box::new(def),
            };
        }
        let info = &self.step.info;
        let source = self.turn.source();
        let session = self.session;
        let options = settings.send;
        let mut sent = session
            .deliver(&draft, signer, options.clone(), info, source)
            .await;
        if let Some(lease) = lease.filter(|_| is_refused(&sent)) {
            let caller = Caller {
                item: info,
                turn: &self.turn,
                options: &options,
                inherits: inherits_auth,
            };
            match session.renew(lease, caller, &mut self.scopes).await {
                Ok(renewed) => {
                    let signer = self.signer(renewed.auth.as_ref());
                    sent = session.deliver(&draft, signer, options, info, source).await;
                }
                Err(error) => self.warn(format!("server từ chối token, và {error}")),
            }
        }
        let first = hops(&sent)
            .first()
            .map(|hop| (&hop.request.url, &hop.request.headers));
        self.request = view::request(&def, first);
        match sent {
            Ok(exchange) => {
                self.session.remember(self.step, &exchange);
                let cookies = self.cookies(&exchange.last().request.url);
                self.run_scripts(Phase::Test, Some(view::response(&exchange)), cookies)
                    .await;
                ItemOutcome::Answered(exchange)
            }
            Err(error) => {
                let Request { url, .. } = draft.unsigned();
                self.test_without_response(self.cookies(&url)).await;
                ItemOutcome::Failed(error)
            }
        }
    }

    /// Postman vẫn chạy script test khi request không gửi được, và có script dựa vào điều đó để thử
    /// lại hay rẽ sang request khác. Request do script gọi thì không: lỗi về thẳng script đã gọi nó.
    async fn test_without_response(&mut self, cookies: Vec<CookieView>) {
        let stops = self.session.stops_at(true, false);
        if self.turn.depth == 0 && !stops && !self.session.preview {
            self.run_scripts(Phase::Test, None, cookies).await;
        }
    }

    /// Chạy lần lượt các script của một pha.
    async fn run_scripts(
        &mut self,
        phase: Phase,
        response: Option<ResponseView>,
        cookies: Vec<CookieView>,
    ) -> Flow {
        let step = self.step;
        for script in step.scripts.iter().filter(|script| script.phase == phase) {
            let context = self.context(script, response.clone(), cookies.clone());
            let turn = self.turn.clone();
            let host = Arc::new(ScriptHost::new(self.session, &step.info, phase, turn));
            let outcome = self
                .session
                .scripts
                .run(
                    Script {
                        phase,
                        source: script.source.to_string(),
                        name: script_name(script),
                        context,
                        timeout: self.session.limits.script,
                    },
                    host.clone(),
                )
                .await;
            let done = host.take_done();
            self.tests.extend(done.tests);
            self.script_errors.extend(done.script_errors);
            self.script_requests += done.requests;
            self.send_failures.extend(done.send_failures);
            self.warn_of_lost(script, &outcome.lost_globals);
            if self.absorb(script, outcome) && phase == Phase::PreRequest {
                return Flow::Skip;
            }
            // Bình thường thì script lỗi không chặn các script sau nó, giống Postman.
            if self.is_stopped() {
                return Flow::Stop;
            }
        }
        Flow::Continue
    }

    fn is_stopped(&self) -> bool {
        let failed = |test: &TestReport| matches!(test.result.status, TestStatus::Failed(_));
        let has_error = !self.script_errors.is_empty();
        self.session
            .stops_at(has_error, self.tests.iter().any(failed))
    }

    fn context(
        &mut self,
        script: &StepScript,
        response: Option<ResponseView>,
        cookies: Vec<CookieView>,
    ) -> Context {
        let info = &self.step.info;
        Context {
            request_id: info.id.clone(),
            request_name: info.name.clone(),
            iteration: self.turn.iteration,
            iteration_count: self.turn.iteration_count,
            location: [&info.parents[..], std::slice::from_ref(&info.name)].concat(),
            owner: script.owner.clone(),
            scopes: mem::take(&mut self.scopes),
            request: self.request.clone(),
            response,
            cookies,
        }
    }

    fn absorb(&mut self, script: &StepScript, outcome: Outcome) -> bool {
        self.scopes = outcome.scopes;
        self.session.listener.reveal(Reveal::Scopes(&self.scopes));
        match script.phase {
            Phase::PreRequest => {
                self.request = outcome.request;
                self.scripts.before_request += 1;
            }
            Phase::Test => self.scripts.test += 1,
        }
        self.next = outcome.next_request.or(self.next.take());
        self.visualizer = outcome.visualizer.or(self.visualizer.take());
        self.tests
            .extend(outcome.tests.into_iter().map(|result| TestReport {
                phase: script.phase,
                owner: script.owner.clone(),
                result,
            }));
        self.script_errors
            .extend(outcome.error.map(|error| ScriptFailure {
                phase: script.phase,
                owner: script.owner.clone(),
                error,
            }));
        outcome.skip_request
    }

    fn warn_of_lost(&self, script: &StepScript, globals: &[String]) {
        const SHOWN: usize = 10;
        if globals.is_empty() {
            return;
        }
        let more = match globals.len().saturating_sub(SHOWN) {
            0 => String::new(),
            count => format!(" và {count} biến khác"),
        };
        let names = globals[..globals.len().min(SHOWN)].join(", ");
        let name = script_name(script);
        self.warn(format!(
            "môi trường chạy script phải dựng lại sau {name}, nên các script sau không còn biến toàn cục: {names}{more}"
        ));
    }

    /// Request sau khi script sửa. Không sửa gì thì dùng bản gốc, khỏi đọc lại từ JSON.
    fn edited_request(&self, original: &Value) -> Result<RequestDef, String> {
        if self.request == *original {
            return Ok(self.step.request.clone());
        }
        RequestDef::from_value(&self.request)
            .map_err(|error| format!("script sửa request thành dạng không đọc được: {error}"))
    }

    async fn resolve(
        &mut self,
        def: &RequestDef,
        settings: &RequestSettings,
    ) -> Result<RequestDef, String> {
        let mut responses = HashMap::new();
        loop {
            let filled = self.fill(def, settings, &responses);
            let Some(wanted) = filled.wanted.first() else {
                self.request = view::request(&filled.def, None);
                return self.accept(filled);
            };
            let value = self.respond(wanted).await;
            responses.insert(wanted.clone(), value);
        }
    }

    fn fill(
        &self,
        def: &RequestDef,
        settings: &RequestSettings,
        responses: &HashMap<ResponseRef, Result<String, String>>,
    ) -> Filled {
        let config = &self.session.tools.config;
        let variables = Variables {
            scopes: &self.scopes,
            environment: &config.environment,
            files: &config.files,
            answers: &self.session.questions,
            responses,
            defaults: !self.session.preview,
            found: RefCell::default(),
            depth: Cell::default(),
            touched: Cell::default(),
        };
        variables.fill(def, |method| sends_body(method, settings))
    }

    /// Phần của response một request khác, có thể phải gửi request đó trước.
    async fn respond(&mut self, wanted: &ResponseRef) -> Result<String, String> {
        let (value, sent) = self.session.respond(wanted, &self.turn, &self.scopes).await;
        if let Some(Finished { report, scopes, .. }) = sent {
            self.tests.extend(report.tests);
            self.script_errors.extend(report.script_errors);
            self.script_requests += report.script_requests;
            self.send_failures.extend(report.send_failures);
            self.scopes = Scopes {
                local: mem::take(&mut self.scopes.local),
                ..scopes
            };
        }
        value
    }

    fn accept(&self, filled: Filled) -> Result<RequestDef, String> {
        for variable in &filled.derived {
            self.session.listener.reveal(Reveal::Variable(variable));
        }
        if !filled.failed.is_empty() {
            let text = filled.failed.join("\n");
            if !self.session.preview {
                return Err(text);
            }
            self.warn(text);
        }
        let strict = self.session.require_variables;
        // Đăng nhập mà thiếu mã OTP thì chắc chắn hỏng, và có nơi khóa tài khoản sau vài lần như vậy.
        let must_answer = strict || self.turn.errand.for_token;
        let texts = [
            ("biến chưa khai báo", &filled.missing, strict),
            ("chưa trả lời", &filled.unanswered, must_answer),
        ];
        for (what, names, is_fatal) in texts {
            if names.is_empty() {
                continue;
            }
            let text = format!("{what}: {}", names.join(", "));
            if is_fatal {
                return Err(text);
            }
            self.warn(text);
        }
        Ok(filled.def)
    }

    fn cookies(&self, url: &WireUrl) -> Vec<CookieView> {
        let mut found = self.session.tools.jar().matching(url);
        // Cookie không tên vẫn được gửi, nhưng script của Postman không thấy nó.
        found.retain(|cookie| !cookie.name.is_empty());
        found.into_iter().map(view::cookie).collect()
    }

    fn warn(&self, text: String) {
        self.session.warn(&self.step.info, text);
    }
}

/// Server không nhận token. Đã đi qua chuyển hướng thì 401 là của trang khác, và request có thể đã được
/// xử lý.
fn is_refused(sent: &Delivery) -> bool {
    let answered = sent
        .as_ref()
        .is_ok_and(|exchange| exchange.response().status == 401);
    answered && hops(sent).len() == 1
}

fn script_name(script: &StepScript) -> String {
    let phase = match script.phase {
        Phase::PreRequest => "prerequest",
        Phase::Test => "test",
    };
    format!("{}/{phase}", script.owner)
}
