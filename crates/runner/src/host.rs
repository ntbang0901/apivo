use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Instant,
};

use apivo_cookies::Cookie;
use apivo_core::{Exchange, Hop, Scopes, Variable, WireUrl};
use apivo_http::{Guard, ProxyOverride, SendOptions};
use apivo_model::{Encoding, FormContent, RequestDef, Settings, UrlDef};
use apivo_script::{
    COVERED, CookieCall, CookieView, DatasetCall, Host, HostError, LogLevel, Phase, RunCall,
    RunReply, SendReply, TestResult, VaultCall,
};
use async_trait::async_trait;
use serde_json::{Value, json};

use crate::{
    comments::strip_json_comments,
    cookie_gate::is_own,
    draft::Draft,
    event::{
        Event, ItemOutcome, QueryReport, Reveal, ScriptFailure, SendFailure, Source, TestReport,
    },
    item::{Finished, Turn},
    node_error,
    plan::{ItemInfo, StepScript, find_next},
    seal::{Cover, SealGuard},
    session::Session,
    tokens::Caller,
    vault::{LoginSecrets, ScriptAsker},
    view,
};

/// A script calls a request whose script calls another: at most this deep.
const MAX_DEPTH: u32 = 10;

const PREVIEWING: &str = "scripts do not send requests during a preview";

/// Does for scripts what they cannot do themselves.
pub(crate) struct ScriptHost {
    session: Arc<Session>,
    item: Arc<ItemInfo>,
    phase: Phase,
    owner: String,
    source: Arc<str>,
    turn: Turn,
    /// Set when this script runs sealed: covers what it gets back.
    cover: Option<Arc<Cover>>,
    /// Hosts the running request is sent to.
    hosts: Vec<String>,
    /// The running request's own proxy, see `item/proxy.rs`.
    proxy: Result<Option<ProxyOverride>, String>,
    done: Mutex<Done>,
}

/// What scripts asked to send, counted against the running request.
#[derive(Default)]
pub(crate) struct Done {
    /// These two come from requests called with `pm.execution.runRequest`.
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
        hosts: Vec<String>,
        proxy: Result<Option<ProxyOverride>, String>,
        cover: Option<Arc<Cover>>,
    ) -> Self {
        Self {
            session: session.clone(),
            item: item.clone(),
            phase: script.phase,
            owner: script.owner.clone(),
            source: script.source.clone(),
            turn,
            cover,
            hosts,
            proxy,
            done: Mutex::default(),
        }
    }

    pub fn take_done(&self) -> Done {
        std::mem::take(&mut *self.done())
    }

    fn done(&self) -> MutexGuard<'_, Done> {
        self.done.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `code` is `None` when the request was invalid and not sent.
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
        let mut cookies = self.session.tools.jar().matching(url);
        if let Some(gate) = &self.session.cookie_gate
            && !gate.allows(&self.asker(), &url.host)
        {
            // Cookies this very send just set were already visible to the script in the headers.
            let given: Vec<_> = exchange.hops().flat_map(set_cookies).collect();
            cookies.retain(|cookie| {
                is_own(cookie, &self.hosts)
                    || given.contains(&(cookie.name.as_str(), cookie.value.as_str()))
            });
        }
        let reply = view::reply(exchange, cookies);
        match &self.cover {
            Some(cover) => SendReply {
                response: cover.response(reply.response),
                cookies: cover.cookies(reply.cookies),
            },
            None => reply,
        }
    }

    fn veiled(&self, cookies: Vec<CookieView>) -> Vec<CookieView> {
        match &self.cover {
            Some(cover) => cover.cookies(cookies),
            None => cookies,
        }
    }

    fn asker(&self) -> ScriptAsker {
        ScriptAsker {
            item: self.item.clone(),
            phase: self.phase,
            owner: self.owner.clone(),
            source: self.source.clone(),
        }
    }

    async fn may_read(&self, host: &str, cookies: &[Cookie]) -> Result<(), HostError> {
        let Some(gate) = &self.session.cookie_gate else {
            return Ok(());
        };
        let asker = self.asker();
        if cookies.iter().all(|cookie| is_own(cookie, &self.hosts)) || gate.allows(&asker, host) {
            return Ok(());
        }
        let _hold = self.session.scripts.hold();
        if gate.ask(&asker, host).await {
            return Ok(());
        }
        Err(plain(format!(
            "the script of \"{}\" is not allowed to read cookies of {host}",
            asker.owner
        )))
    }

    async fn run_nested(&self, call: &RunCall) -> Result<Finished, HostError> {
        if self.turn.depth >= MAX_DEPTH {
            return Err(plain(format!(
                "runRequest is nested more than {MAX_DEPTH} levels deep"
            )));
        }
        let steps = &self.session.steps;
        let all: Vec<usize> = (0..steps.len()).collect();
        let at = find_next(steps, &all, &call.name_or_id)
            .ok_or_else(|| plain(format!("no request is named \"{}\"", call.name_or_id)))?;
        // Only HTTP requests pass the doorkeeper of a run that seals something.
        if self.session.seal.is_some() && steps[at].call.is_some() {
            return Err(plain(
                "a script cannot call this kind of request while a script here is unreviewed",
            ));
        }
        let mut scopes = call.scopes.clone();
        for (key, value) in &call.variables {
            scopes.local.set(key, value.clone());
        }
        self.session.listener.reveal(Reveal::Scopes(&scopes));
        let step = &steps[at];
        let mut turn = self.turn.inside(&step.info);
        turn.sealed |= self.cover.is_some();
        Ok(Box::pin(self.session.perform(step, turn, scopes)).await)
    }

    fn warn(&self, text: &str) {
        self.session.warn(&self.item, text.to_owned());
    }

    /// Files in a request built by a script are dropped, since scripts may not read files.
    fn without_files(&self, def: &mut RequestDef) {
        let Some(body) = &mut def.body else { return };
        let before = body.formdata.len();
        body.formdata
            .retain(|part| !matches!(part.content, FormContent::Files(_)));
        let had_file = body.file.take().is_some();
        if had_file || body.formdata.len() != before {
            self.warn("scripts cannot send files, so the file parts were removed");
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

    /// No variable substitution and no collection auth.
    async fn send_request(&self, request: Value) -> Result<SendReply, HostError> {
        if self.session.preview {
            return Err(plain(PREVIEWING));
        }
        let mut def = RequestDef::from_value(&request).map_err(plain)?;
        self.without_files(&mut def);
        strip_json_comments(&mut def);
        // A GET from a script keeps its body, unlike a normal request.
        let keep_body = json!({"disableBodyPruning": true});
        let own = Settings(keep_body.as_object().cloned().unwrap_or_default());
        let mut settings = self.session.request_settings(&own);
        settings.send.proxy = self.proxy.clone().map_err(plain)?;
        self.done().requests += 1;
        let draft = Draft::new(&def, &settings, &self.session.tools.config.files);
        let draft = draft.map_err(|error| {
            self.warn(&format!("the script could not send a request: {error}"));
            self.send_failed(&def, None, error.to_string());
            node_error::from_url(&def).unwrap_or_else(|| plain(error))
        })?;
        let caller = Caller {
            item: &self.item,
            turn: &self.turn,
            options: &settings.send,
            inherits: false,
            // The script passes values directly rather than through a template, so only text matching finds them.
            secrets: &LoginSecrets::default(),
        };
        // A script's own request has no variable scopes for a login request to write to.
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
        let sealed = match (&self.cover, &self.session.seal) {
            (Some(_), Some(seal)) => {
                let request = draft.unsigned();
                if !seal.lets(&request.method, &request.url) {
                    let reason = format!(
                        "this script has not been reviewed, so it may only read from addresses you \
                         already use, not send {} to {}",
                        request.method,
                        request.url.host_header()
                    );
                    self.send_failed(&def, None, reason.clone());
                    return Err(plain(reason));
                }
                Some(Arc::new(SealGuard(seal.clone())) as Arc<dyn Guard>)
            }
            _ => None,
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
                SendOptions {
                    guard: sealed,
                    ..settings.send
                },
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
                // The other request's local variables, those passed to it included, do not leak out.
                local: call.scopes.local,
                ..scopes
            },
        }
    }

    async fn cookies(&self, call: CookieCall) -> Result<Vec<CookieView>, HostError> {
        let jar = self.session.tools.jar();
        let found = match call {
            CookieCall::Get { url, name } => {
                let url = wire(&url)?;
                let mut found = jar.matching(&url);
                found.retain(|cookie| cookie.name == name);
                self.may_read(&url.host, &found).await?;
                found
            }
            CookieCall::All { url } => {
                let url = wire(&url)?;
                let found = jar.matching(&url);
                self.may_read(&url.host, &found).await?;
                found
            }
            CookieCall::Set { url, .. }
            | CookieCall::Unset { url, .. }
            | CookieCall::Clear { url }
                if self.cover.is_some() && !self.hosts.contains(&wire(&url)?.host) =>
            {
                return Err(plain(
                    "this script has not been reviewed, so it may only change cookies of the \
                     address its request goes to",
                ));
            }
            CookieCall::Set { cookie: view, .. }
                if self.cover.is_some() && view.value.contains(COVERED) =>
            {
                vec![]
            }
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
        Ok(self.veiled(found.into_iter().map(view::cookie).collect()))
    }

    async fn dataset(&self, call: DatasetCall) -> Result<Value, HostError> {
        if self.cover.is_some() {
            return Err(plain(
                "this script has not been reviewed, so it cannot query datasets",
            ));
        }
        let Some(datasets) = &self.session.datasets else {
            return Err(plain("no dataset is available to pm.datasets here"));
        };
        match call {
            DatasetCall::Open(query) => {
                if self.session.preview {
                    return Err(plain("scripts do not query datasets during a preview"));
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
            return Err(plain("scripts cannot use the vault during a preview"));
        }
        if self.cover.is_some() {
            return Err(plain(
                "this script has not been reviewed, so it cannot use the vault",
            ));
        }
        let Some(vault) = &self.session.vault else {
            return Err(plain("no vault is available to pm.vault here"));
        };
        if let VaultCall::Set { value, .. } = &call {
            self.session.listener.reveal(Reveal::Secret(value));
        }
        let is_read = matches!(call, VaultCall::Get { .. });
        let asker = self.asker();
        let _hold = self.session.scripts.hold();
        let secret = vault.script(&asker, call).await.map_err(plain)?;
        // A value just set must be watched too, since the script still holds it.
        if let Some(secret) = &secret {
            self.session.release(secret);
        }
        Ok(secret.filter(|_| is_read).map(|secret| secret.value))
    }
}

/// Each name and value this hop's response sets.
fn set_cookies(hop: &Hop) -> impl Iterator<Item = (&str, &str)> {
    let headers = hop.response.iter();
    headers
        .flat_map(|response| response.headers.get_all("set-cookie"))
        .filter_map(|line| {
            let pair = line.split(';').next()?;
            let (name, value) = pair.split_once('=')?;
            Some((name.trim(), value.trim()))
        })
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
