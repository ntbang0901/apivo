use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    mem,
    sync::Arc,
    time::{Instant, SystemTime},
};

use apivo_auth::Signer;
use apivo_core::{Auth, Headers, Request, Scopes, WireUrl};
use apivo_dynamic::expression::ResponseRef;
use apivo_http::ProxyOverride;
use apivo_model::{PROXY_KEY, RequestDef};
use apivo_script::{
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
    seal::{Cover, SealGuard, keep_target, uncover},
    session::{Sealed, Session},
    settings::RequestSettings,
    tokens::{Authorized, Caller, Lease, without_paste},
    variables::{Filled, Variables},
    vault::{Carried, LoginSecrets, Taken, Tracer, VAULT_PREFIX, VaultSecret},
    view,
};

mod called;
mod proxy;

/// Which iteration and attempt this request is running.
#[derive(Clone, Debug)]
pub(crate) struct Turn {
    pub position: usize,
    pub iteration: u32,
    pub iteration_count: u32,
    pub attempt: u32,
    /// Above 0 when this request is sent on behalf of another.
    pub depth: u32,
    /// Why it must be sent. This request is last in `waiting`.
    pub errand: Errand,
    /// A script nobody has reviewed asked for this request.
    pub sealed: bool,
}

impl Turn {
    /// The turn of a request on its own, outside any run.
    pub fn alone(step: &Step, errand: Errand) -> Self {
        Self {
            position: 0,
            iteration: 0,
            iteration_count: 1,
            attempt: 1,
            depth: 0,
            errand: errand.with(&step.info.id),
            sealed: false,
        }
    }

    /// The turn of a request the running one has to wait for.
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
    /// Variables after all of this request's scripts. Not in `report`, because reports keep every
    /// `report` until the run ends.
    pub scopes: Scopes,
    pub next: Option<NextRequest>,
}

impl Session {
    /// One whole request: pre-request script, substitution, signing, sending, test script.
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
                // The outermost request collects every warning when it finishes, see `Session::warnings`.
                warnings: vec![],
            },
            scopes: work.scopes,
        }
    }
}

impl Session {
    /// Substitutes `def` the way the request at `step` would. Also returns the vault items that gave a
    /// value, including through another request's response.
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

/// The result of running the post-response scripts again.
#[derive(Clone, Debug)]
pub struct Retested {
    pub tests: Vec<TestReport>,
    pub script_errors: Vec<ScriptFailure>,
    pub send_failures: Vec<SendFailure>,
    /// `pm.sendRequest` calls completed. Unlike the main request, these are really sent.
    pub script_requests: u32,
    pub visualizer: Option<Visualizer>,
    pub warnings: Vec<String>,
    pub scopes: Scopes,
}

/// The request that went and the answer received, to run scripts again without resending.
#[derive(Clone, Debug)]
pub struct Replay {
    /// URL and headers exactly as they went on the network.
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
        // Nothing is sent, so the vault is not opened and no other request is sent for its response:
        // where they are needed the script sees `{{…}}`.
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
        // A post-response script may still send requests, which must take the right route.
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
    /// Hosts this request goes to: from the saved URL, then those that actually received it.
    hosts: Vec<String>,
    /// Proxy of this request and of the script requests it sends. The error is why it could not be read.
    proxy: Result<Option<ProxyOverride>, String>,
    /// The request as v2.1 JSON, which scripts read and edit.
    request: Value,
    next: Option<NextRequest>,
    tests: Vec<TestReport>,
    scripts: ScriptCount,
    script_errors: Vec<ScriptFailure>,
    script_requests: u32,
    send_failures: Vec<SendFailure>,
    visualizer: Option<Visualizer>,
}

/// What to do after a script phase.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Flow {
    Continue,
    /// The script called `pm.execution.skipRequest()`.
    Skip,
    /// Something failed in a run asked to stop at the first failure.
    Stop,
}

/// A request ready to sign and send.
struct Built {
    def: RequestDef,
    draft: Draft,
    signer: Option<Signer>,
    /// Auth as the user wrote it, not substituted.
    typed_auth: Option<Auth>,
    lease: Option<Lease>,
    inherits_auth: bool,
    login: LoginSecrets,
    carried: Vec<Carried>,
}

/// A substituted request, before looking at what is missing.
struct Resolved {
    filled: Filled,
    login: LoginSecrets,
    /// Where vault items sit in the request.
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
            // Leave the error: the pre-request script may set the variable the proxy needs.
            let mut early = Box::new(self.session.request_settings(&self.step.settings));
            let _ = Box::pin(self.route(&mut early)).await;
        }
        let flow = self.run_scripts(Phase::PreRequest, None, vec![]).await;
        if flow == Flow::Skip {
            return ItemOutcome::Skipped;
        }
        // A normal request is still sent when its pre-request script fails; a request called by a script
        // is not.
        let nested_failed = self.turn.depth > 0 && !self.script_errors.is_empty();
        if flow == Flow::Stop || nested_failed {
            self.warn("the pre-request script failed, so the request was not sent".to_owned());
            return ItemOutcome::Skipped;
        }
        let mut settings = self.session.request_settings(&self.step.settings);
        // A request sent on behalf runs inside the one waiting, so large parts must not sit on the stack.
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
        // A request's own auth starts over every time.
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
        // The token refresh below reads `settings`, so the protocol upgrade lives only in this copy.
        if self.turn.depth == 0 && !self.turn.errand.for_token {
            options.upgrade.clone_from(&session.upgrade);
        }
        if let Some(seal) = session.seal.as_ref().filter(|_| self.turn.sealed) {
            options.guard = Some(Arc::new(SealGuard(seal.clone())));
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
                Err(reason) => self.warn(format!("the server rejected the token, and {reason}")),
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

    /// Gets another token to replace the one the server rejected.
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
            // Only now is the token request needed, so its variables and secrets were not asked for before.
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

    /// Test scripts still run when the request could not be sent, and some rely on it to retry or branch.
    /// Requests called by a script do not: the error goes straight back to the caller.
    async fn test_without_response(&mut self, cookies: Vec<CookieView>) {
        let stops = self.session.stops_at(true, false);
        if self.turn.depth == 0 && !stops && !self.session.preview {
            self.run_scripts(Phase::Test, None, cookies).await;
        }
    }

    /// Runs the scripts of one phase in order.
    async fn run_scripts(
        &mut self,
        phase: Phase,
        response: Option<ResponseView>,
        cookies: Vec<CookieView>,
    ) -> Flow {
        let step = self.step;
        for script in step.scripts.iter().filter(|script| script.phase == phase) {
            let seal = self.session.seal.as_ref();
            let cover = seal
                .filter(|seal| seal.covers(&script.source))
                .map(|_| Arc::new(self.cover()));
            let mut context = self.context(script, response.clone(), cookies.clone());
            let real = cover.as_ref().map(|cover| {
                let real = context.request.clone();
                context.request = cover.request(&real);
                context.response = context.response.take().map(|view| cover.response(view));
                context.cookies = cover.cookies(mem::take(&mut context.cookies));
                context.veil = Some(cover.clone());
                (real, context.request.clone())
            });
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
                cover,
            ));
            let mut outcome = self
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
            if let Some((real, shown)) = real {
                outcome.request = uncover(&real, &shown, mem::take(&mut outcome.request));
                if keep_target(&real, &mut outcome.request) {
                    self.warn(format!(
                        "the script of \"{}\" has not been reviewed, so its change of method or \
                         address was left out",
                        script.owner
                    ));
                }
            }
            let done = host.take_done();
            self.tests.extend(done.tests);
            self.script_errors.extend(done.script_errors);
            self.script_requests += done.requests;
            self.send_failures.extend(done.send_failures);
            self.warn_of_lost(script, &outcome.lost_globals);
            if self.absorb(script, outcome) && phase == Phase::PreRequest {
                return Flow::Skip;
            }
            // Normally a failing script does not stop the ones after it.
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

    fn cover(&self) -> Cover {
        Cover::new(
            &self.scopes,
            &self.step.request,
            self.step.inherited_auth.as_ref(),
            self.session.released.clone(),
            self.session.steps.iter().map(|step| {
                let proxy = step.settings.0.get(PROXY_KEY);
                let proxy = proxy.map(ToString::to_string).unwrap_or_default();
                format!(
                    "{} {} {proxy}",
                    step.request.method,
                    step.request.url.text()
                )
            }),
        )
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
            veil: None,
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
            count => format!(" and {count} more"),
        };
        let names = globals[..globals.len().min(SHOWN)].join(", ");
        let name = script_name(script);
        self.warn(format!(
            "the script environment had to be rebuilt after {name}, so later scripts no longer have these globals: {names}{more}"
        ));
    }

    /// The request after script edits. Without edits the original is used, with no JSON round trip.
    fn edited_request(&self, original: &Value) -> Result<RequestDef, String> {
        if self.request == *original {
            return Ok(self.step.request.clone());
        }
        RequestDef::from_value(&self.request).map_err(|error| {
            format!("a script changed the request into a form that cannot be read: {error}")
        })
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

    /// A part of another request's response, sending that request first if needed.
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

    /// Reports the values just computed before they can reach scripts or reports.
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
        // A login without its one-time code is bound to fail, and some servers lock accounts after a few.
        let must_answer = strict || self.turn.errand.for_token;
        let has_vault = self.session.vault.is_some();
        let is_item = |name: &String| has_vault && name.starts_with(VAULT_PREFIX);
        let (items, names) = filled.missing.into_iter().partition(is_item);
        type Say = fn(&str) -> String;
        let texts: [(Say, Vec<String>, _); 3] = [
            (
                |names| format!("undeclared variables: {names}"),
                names,
                strict,
            ),
            (
                |names| format!("no usable vault item for: {names}"),
                items,
                strict,
            ),
            (
                |names| format!("unanswered: {names}"),
                filled.unanswered,
                must_answer,
            ),
        ];
        for (say, names, is_fatal) in texts {
            if names.is_empty() {
                continue;
            }
            let text = say(&names.join(", "));
            if is_fatal {
                return Err(text);
            }
            self.warn(text);
        }
        Ok(filled.def)
    }

    /// The request as post-response scripts and reports see it.
    fn show(&mut self, def: &RequestDef, sent: Option<(&WireUrl, &Headers)>) {
        self.request = self.session.released.masked(view::request(def, sent));
    }

    fn cookies(&self, url: &WireUrl) -> Vec<CookieView> {
        let mut found = self.session.tools.jar().matching(url);
        // Nameless cookies are still sent, but scripts do not see them.
        found.retain(|cookie| !cookie.name.is_empty());
        found.into_iter().map(view::cookie).collect()
    }

    fn warn(&self, text: String) {
        self.session.warn(&self.step.info, text);
    }
}

/// The server rejected the token. After a redirect the 401 is another page's, and the request may
/// already have been handled.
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
