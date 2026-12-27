use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    mem,
    sync::Arc,
    time::{Instant, SystemTime},
};

use s1post_auth::Signer;
use s1post_core::{Auth, Headers, Request, Scopes, WireUrl};
use s1post_dynamic::expression::ResponseRef;
use s1post_http::ProxyOverride;
use s1post_model::RequestDef;
use s1post_script::{
    Context, CookieView, NextRequest, Outcome, Phase, ResponseView, Script, TestStatus, Visualizer,
};
use serde_json::Value;

use crate::{
    cookie_gate::saved_host,
    draft::{Draft, sends_body},
    event::{
        Delivery, ItemOutcome, ItemReport, Reveal, ScriptCount, ScriptFailure, SendFailure, Source,
        TestReport, hops,
    },
    host::ScriptHost,
    plan::{ItemInfo, Step, StepScript},
    saved::Errand,
    session::{Sealed, Session},
    settings::RequestSettings,
    tokens::{Authorized, Caller, Lease, without_paste},
    variables::{Filled, Variables},
    vault::{Carried, LoginSecrets, Taken, Tracer, VAULT_PREFIX, VaultSecret},
    view,
};

mod called;
mod proxy;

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
    /// Lượt của một request đứng một mình, ngoài mọi lần chạy.
    pub fn alone(step: &Step, errand: Errand) -> Self {
        Self {
            position: 0,
            iteration: 0,
            iteration_count: 1,
            attempt: 1,
            depth: 0,
            errand: errand.with(&step.info.id),
        }
    }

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
        let mut work = Work::new(self, step, turn, scopes);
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

impl Session {
    /// Thay biến cho `def` theo đúng vòng của request ở `step`. Trả kèm những mục trong két đã đưa giá
    /// trị vào, kể cả đi vòng qua response của request khác.
    pub async fn substitute(
        self: &Arc<Self>,
        step: &Step,
        turn: Turn,
        scopes: Scopes,
        def: &RequestDef,
    ) -> Result<(Filled, Vec<VaultSecret>), String> {
        let settings = self.request_settings(&step.settings);
        let mut work = Work::new(self, step, turn, scopes);
        let resolved = work.resolve(def, &settings).await?;
        let mut items = resolved.login.items;
        items.extend(resolved.carried.iter().map(|one| one.secret().clone()));
        items.extend(self.released.found_in(&resolved.filled.def));
        Ok((resolved.filled, items))
    }
}

/// Kết quả của việc chạy lại các script sau response.
#[derive(Clone, Debug)]
pub struct Retested {
    pub tests: Vec<TestReport>,
    pub script_errors: Vec<ScriptFailure>,
    pub send_failures: Vec<SendFailure>,
    /// Số lượt `pm.sendRequest` đã xong. Khác với request chính, chúng vẫn được gửi thật.
    pub script_requests: u32,
    pub visualizer: Option<Visualizer>,
    pub warnings: Vec<String>,
    pub scopes: Scopes,
}

/// Request đã đi và câu trả lời đã nhận, để chạy lại script mà không gửi nữa.
#[derive(Clone, Debug)]
pub struct Replay {
    /// URL và header đúng như lúc đi ra mạng.
    pub url: WireUrl,
    pub headers: Headers,
    pub response: ResponseView,
}

impl Session {
    pub async fn test_again(
        self: &Arc<Self>,
        step: &Step,
        turn: Turn,
        scopes: Scopes,
        replay: Replay,
    ) -> Retested {
        let mut work = Work::new(self, step, turn, scopes);
        // Không gửi gì nên cũng không mở két và không gửi request khác để lấy response: chỗ nào cần tới
        // chúng thì script thấy nguyên `{{…}}`.
        let filled = work
            .variables(&HashMap::new(), &Taken::new())
            .fill(&step.request, |_| true);
        work.reveal(&filled);
        let Replay {
            url,
            headers,
            response,
        } = replay;
        work.show(&filled.def, Some((&url, &headers)));
        // Script sau vẫn có thể gửi request, và request đó phải đi đúng đường.
        let mut settings = self.request_settings(&step.settings);
        let _ = Box::pin(work.route(&mut settings)).await;
        let cookies = work.cookies(&url);
        work.run_scripts(Phase::Test, Some(response), cookies).await;
        Retested {
            tests: work.tests,
            script_errors: work.script_errors,
            send_failures: work.send_failures,
            script_requests: work.script_requests,
            visualizer: work.visualizer,
            warnings: self.take_warnings(),
            scopes: work.scopes,
        }
    }
}

struct Work<'a> {
    session: &'a Arc<Session>,
    step: &'a Step,
    turn: Turn,
    scopes: Scopes,
    /// Máy mà request này gửi tới: theo URL đã lưu, rồi những máy đã thật sự nhận nó.
    hosts: Vec<String>,
    /// Proxy riêng của request này và của những request script nó gửi. Lỗi là lý do chưa đọc được.
    proxy: Result<Option<ProxyOverride>, String>,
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
    /// Phần xác thực như người dùng viết, chưa thay biến.
    typed_auth: Option<Auth>,
    lease: Option<Lease>,
    inherits_auth: bool,
    login: LoginSecrets,
    carried: Vec<Carried>,
}

/// Request đã thay biến, chưa xét những gì còn thiếu.
struct Resolved {
    filled: Filled,
    login: LoginSecrets,
    /// Các mục trong két nằm ở đâu trong request.
    carried: Vec<Carried>,
}

impl<'a> Work<'a> {
    fn new(session: &'a Arc<Session>, step: &'a Step, turn: Turn, scopes: Scopes) -> Self {
        Self {
            session,
            step,
            turn,
            hosts: saved_host(&step.request.url.text(), &scopes)
                .into_iter()
                .collect(),
            scopes,
            proxy: Ok(None),
            request: view::request(&step.request, None),
            next: None,
            tests: vec![],
            scripts: ScriptCount::default(),
            script_errors: vec![],
            script_requests: 0,
            send_failures: vec![],
            visualizer: None,
        }
    }

    async fn go(&mut self) -> ItemOutcome {
        let step = self.step;
        if let Some(call) = &step.call {
            return Box::pin(self.call(call)).await;
        }
        let original = self.request.clone();
        if self
            .step
            .scripts
            .iter()
            .any(|one| one.phase == Phase::PreRequest)
        {
            // Lỗi thì để đó: script trước có thể là nơi đặt biến mà proxy cần.
            let mut early = Box::new(self.session.request_settings(&self.step.settings));
            let _ = Box::pin(self.route(&mut early)).await;
        }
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
        let mut settings = self.session.request_settings(&self.step.settings);
        // Request gửi kèm chạy lồng trong request đang chờ nó, nên những phần lớn không được nằm trên ngăn xếp.
        let routed = Box::pin(self.route(&mut settings)).await;
        let built = match routed {
            Ok(()) => Box::pin(self.build(&original, &settings)).await,
            Err(reason) => Err(reason),
        };
        match built {
            Ok(built) => Box::pin(self.send(built, settings)).await,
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
        let Resolved {
            filled,
            login,
            carried,
        } = self.resolve(&def, settings).await?;
        self.show(&filled.def, None);
        let typed_auth = def.auth;
        let def = self.accept(filled)?;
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
            secrets: &login,
        };
        let authorizing = self
            .session
            .authorize(def.auth.clone(), caller, &mut self.scopes);
        let Authorized { auth, lease } = Box::pin(authorizing)
            .await
            .map_err(|error| error.to_string())?;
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
            typed_auth,
            lease,
            inherits_auth,
            login,
            carried,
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
            typed_auth,
            lease,
            inherits_auth,
            login,
            carried,
        } = built;
        if self.session.preview {
            let Sealed {
                request, problem, ..
            } = self.session.seal(&draft, signer.as_mut());
            problem.into_iter().for_each(|text| self.warn(text));
            self.show(&def, Some((&request.url, &request.headers)));
            return ItemOutcome::Preview {
                request: Box::new(request),
                unsigned: Box::new(def),
                login,
                proxy: settings.send.proxy.clone(),
            };
        }
        let info = &self.step.info;
        let source = self.turn.source();
        let session = self.session;
        let mut options = settings.send.clone();
        // Lần xin token làm mới ở dưới đọc `settings`, nên lời xin đổi giao thức chỉ nằm trong bản này.
        if self.turn.depth == 0 && !self.turn.errand.for_token {
            options.upgrade.clone_from(&session.upgrade);
        }
        let mut sent = session
            .deliver(&draft, signer, options.clone(), info, source, &carried)
            .await;
        if let Some(lease) = lease.filter(|_| is_refused(&sent)) {
            let typed = typed_auth.as_ref();
            let renewing = self.renew(lease, login, typed, inherits_auth, &settings);
            match renewing.await {
                Ok(signer) => {
                    sent = session
                        .deliver(&draft, signer, options, info, source, &carried)
                        .await;
                }
                Err(reason) => self.warn(format!("server từ chối token, và {reason}")),
            }
        }
        let first = hops(&sent)
            .first()
            .map(|hop| (&hop.request.url, &hop.request.headers));
        self.show(&def, first);
        let reached = hops(&sent)
            .into_iter()
            .map(|hop| hop.request.url.host.clone());
        self.hosts.extend(reached);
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

    /// Lấy token khác thay cho cái server vừa từ chối.
    async fn renew(
        &mut self,
        mut lease: Lease,
        mut secrets: LoginSecrets,
        typed: Option<&Auth>,
        inherits: bool,
        settings: &RequestSettings,
    ) -> Result<Option<Signer>, String> {
        if lease.pasted
            && let Some(typed) = typed
        {
            // Tới lúc này mới cần tới cách xin token, nên biến và bí mật trong đó chưa được đòi.
            let only_auth = RequestDef {
                auth: Some(without_paste(typed)),
                ..RequestDef::default()
            };
            let resolved = self.resolve(&only_auth, settings).await?;
            secrets = resolved.login;
            let def = self.accept(resolved.filled)?;
            lease.auth = def.auth.unwrap_or(lease.auth);
        }
        let caller = Caller {
            item: &self.step.info,
            turn: &self.turn,
            options: &settings.send,
            inherits,
            secrets: &secrets,
        };
        let renewing = self.session.renew(lease, caller, &mut self.scopes);
        let renewed = renewing.await.map_err(|error| error.to_string())?;
        Ok(self.signer(renewed.auth.as_ref()))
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
            let hosts = self.hosts.clone();
            let proxy = self.proxy.clone();
            let host = Arc::new(ScriptHost::new(
                self.session,
                &step.info,
                script,
                turn,
                hosts,
                proxy,
            ));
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
            Phase::Test | Phase::Mock => self.scripts.test += 1,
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
    ) -> Result<Resolved, String> {
        let mut responses = HashMap::new();
        let mut taken = Taken::new();
        loop {
            let filled = self
                .variables(&responses, &taken)
                .fill(def, |method| sends_body(method, settings));
            if !filled.items.is_empty() {
                self.session.warm(&filled.items).await;
                for name in filled.items {
                    let secret = self.session.secret(&name).await?;
                    taken.insert(name, secret);
                }
                continue;
            }
            if let Some(wanted) = filled.wanted.first() {
                let value = self.respond(wanted).await;
                responses.insert(wanted.clone(), value);
                continue;
            }
            self.reveal(&filled);
            let variables = self.variables(&responses, &taken);
            let tracer = Tracer {
                variables: &variables,
                taken: &taken,
            };
            return Ok(Resolved {
                carried: tracer.carried(def, &filled.def),
                login: LoginSecrets {
                    items: tracer.in_login(def, &filled.def),
                    computed: filled.unsealed.clone(),
                },
                filled,
            });
        }
    }

    fn variables<'v>(
        &'v self,
        responses: &'v HashMap<ResponseRef, Result<String, String>>,
        taken: &'v Taken,
    ) -> Variables<'v> {
        let config = &self.session.tools.config;
        Variables {
            scopes: &self.scopes,
            environment: &config.environment,
            files: &config.files,
            answers: &self.session.questions,
            responses,
            vault: self.session.vault.as_ref().map(|_| taken),
            names: &self.session.names,
            defaults: !self.session.preview,
            found: RefCell::default(),
            depth: Cell::default(),
            touched: Cell::default(),
        }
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

    /// Báo những giá trị vừa tính ra trước khi chúng kịp tới tay script hay báo cáo.
    fn reveal(&self, filled: &Filled) {
        for variable in &filled.derived {
            self.session.listener.reveal(Reveal::Variable(variable));
        }
        for value in &filled.unsealed {
            self.session.release_computed(value);
        }
    }

    fn accept(&self, filled: Filled) -> Result<RequestDef, String> {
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
        let has_vault = self.session.vault.is_some();
        let is_item = |name: &String| has_vault && name.starts_with(VAULT_PREFIX);
        let (items, names) = filled.missing.into_iter().partition(is_item);
        let texts: [(_, Vec<String>, _); 3] = [
            ("biến chưa khai báo", names, strict),
            ("két không có mục dùng được cho", items, strict),
            ("chưa trả lời", filled.unanswered, must_answer),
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

    /// Request như script sau và báo cáo sẽ thấy.
    fn show(&mut self, def: &RequestDef, sent: Option<(&WireUrl, &Headers)>) {
        self.request = self.session.released.masked(view::request(def, sent));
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
        Phase::Test | Phase::Mock => "test",
    };
    format!("{}/{phase}", script.owner)
}
