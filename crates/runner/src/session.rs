use std::{
    collections::HashMap,
    ops::Deref,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicU32, AtomicU64, Ordering},
    },
    time::SystemTime,
};

use apivo_auth::{SignContext, Signer, Verdict};
use apivo_cookies::Jar;
use apivo_core::{Auth, Exchange, Header, Request};
use apivo_http::{Client, ConnectionUse, Detour, Guard, SendOptions, Upgrade};
use apivo_model::Settings;
use apivo_script::{Engine, Environment};

use crate::{
    CookieGate,
    call::{Caller, Viewer},
    datasets::Datasets,
    draft::{Draft, Identity},
    event::{Delivery, Event, ItemReport, Lane, Listener, Reveal, Source, hops},
    follow::Relay,
    logins::Logins,
    options::{Limits, RunnerConfig},
    plan::{ItemInfo, Step},
    random,
    reminders::Reminders,
    responses::Fetched,
    saved::SavedRequests,
    seal::{Guards, Seal},
    settings::RequestSettings,
    vault::{Carried, HostGuard, Released, Vault, VaultSecret},
};

/// The most times one request is signed and resent.
const MAX_REPLAYS: u32 = 3;

/// What every run of one `Runner` shares.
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

    pub fn request_settings(
        &self,
        own: &Settings,
        run: &Settings,
        limits: Limits,
    ) -> RequestSettings {
        let base = SendOptions {
            timeout: limits.request,
            max_body: self.config.max_body,
            max_headers: self.config.max_headers,
            ..SendOptions::default()
        };
        RequestSettings::read(&own.over(run), base)
    }

    /// Everything the same except the cookie jar, which is a copy of the current one.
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

/// A signed request with all its headers.
pub(crate) struct Sealed {
    pub request: Request,
    /// Why signing failed.
    pub problem: Option<String>,
    /// Lowercased names of headers signing added or changed.
    signed: Vec<String>,
}

fn added(before: &Request, after: &Request) -> Vec<String> {
    let is_new = |header: &&Header| !before.headers.iter().any(|old| old == *header);
    let new = after.headers.iter().filter(is_new);
    new.map(|header| header.name.to_lowercase()).collect()
}

/// The latest response of each request, by position in `Session::steps`, with when it arrived.
type Heard = HashMap<usize, (SystemTime, Arc<Exchange>)>;

/// A run in progress.
pub(crate) struct Session {
    pub tools: Arc<Tools>,
    /// One JavaScript environment for all scripts of the run.
    pub scripts: Environment,
    /// Every request of the collection, unselected ones included, since scripts can call them.
    pub steps: Arc<Vec<Step>>,
    pub limits: Limits,
    /// The run's send settings, overridden by settings in the collection.
    pub settings: Settings,
    pub require_variables: bool,
    pub stop_on_failure: bool,
    pub stop_on_error: bool,
    pub preview: bool,
    pub vault: Option<Arc<dyn Vault>>,
    pub seal: Option<Arc<dyn Seal>>,
    pub cookie_gate: Option<Arc<dyn CookieGate>>,
    pub datasets: Option<Arc<dyn Datasets>>,
    pub names: Arc<HashMap<String, String>>,
    /// Only the outermost request carries it, see [`crate::RunOptions::upgrade`].
    pub upgrade: Option<Upgrade>,
    /// Like `upgrade`, only the outermost request uses it.
    pub viewer: Option<Viewer>,
    pub callers: Vec<Arc<dyn Caller>>,
    pub released: Arc<Released>,
    pub listener: Arc<dyn Listener>,
    pub reminders: Arc<Reminders>,
    pub logins: Arc<Logins>,
    /// The running iteration.
    pub iteration: AtomicU32,
    /// See [`Lane::beside`].
    pub beside: Option<usize>,
    /// Notes of the running request, including those from requests its scripts call.
    pub warnings: Mutex<Vec<String>>,
    pub saved_requests: Option<Arc<dyn SavedRequests>>,
    pub detours: Vec<Detour>,
    pub questions: Arc<HashMap<String, String>>,
    pub answers: Arc<Mutex<Heard>>,
    pub fetched: Arc<Fetched>,
}

/// The session of whoever opened it. Dropping it closes the script environment, although functions left
/// inside still point back to the session.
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

    /// Whether the run stops at a request with these failures.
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

    /// A separate session for a part running beside others, so scripts and notes do not mix.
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
            vault: self.vault.clone(),
            seal: self.seal.clone(),
            cookie_gate: self.cookie_gate.clone(),
            datasets: self.datasets.clone(),
            names: self.names.clone(),
            upgrade: None,
            viewer: None,
            callers: vec![],
            released: self.released.clone(),
            listener: self.listener.clone(),
            reminders: self.reminders.clone(),
            logins: self.logins.clone(),
            iteration: AtomicU32::new(iteration),
            beside,
            warnings: Mutex::default(),
            saved_requests: self.saved_requests.clone(),
            detours: self.detours.clone(),
            questions: self.questions.clone(),
            // Running at once within an iteration is still that iteration; another iteration starts afresh.
            answers: match beside {
                Some(_) => self.answers.clone(),
                None => Arc::default(),
            },
            fetched: self.fetched.clone(),
        };
        own.open()
    }

    pub fn request_settings(&self, own: &Settings) -> RequestSettings {
        self.tools
            .request_settings(own, &self.settings, self.limits)
    }

    /// A value just left the vault: mask and watch it from here on.
    pub fn release(&self, secret: &VaultSecret) {
        self.listener.reveal(Reveal::Secret(&secret.value));
        self.released.add(secret);
    }

    /// A value a function computed from a vault item: a signature, a base64 form…
    pub fn release_computed(&self, value: &str) {
        self.listener.reveal(Reveal::Secret(value));
        self.released.hide(value);
    }

    /// Announces the items about to be read.
    pub async fn warm(&self, names: &[String]) {
        if let Some(vault) = &self.vault {
            let _hold = self.scripts.hold();
            vault.warm(names).await;
        }
    }

    /// A vault item to put into a request. While waiting for the user to unlock, the script calling this
    /// request is not on the clock.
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

    /// Signs, then adds the generated headers. When signing fails the request is still returned, with why.
    pub fn seal(&self, draft: &Draft, signer: Option<&mut Signer>) -> Sealed {
        let mut request = draft.unsigned();
        let context = SignContext {
            now: SystemTime::now(),
            nonce: &random::text,
        };
        let problem = signer
            .and_then(|signer| signer.sign(&mut request, &context).err())
            .map(|error| format!("could not sign the request: {error}"));
        if problem.is_some() {
            // A half-done signature may leave wrong headers.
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
        self.listener.reveal(Reveal::Login(auth));
        Signer::new(auth)
            .map(Some)
            .map_err(|error| format!("cannot use {} auth: {error}", auth.kind))
    }

    /// Sends, and signs and resends when the server asks (Digest, NTLM).
    ///
    /// A signing failure does not block the send: the server answers 401 and the user sees the note.
    pub async fn deliver(
        &self,
        draft: &Draft,
        mut signer: Option<Signer>,
        mut options: SendOptions,
        item: &Arc<ItemInfo>,
        source: Source,
        carried: &[Carried],
    ) -> Delivery {
        // The caller's own doorkeeper, kept for every attempt below.
        let own = options.guard.take();
        if signer.as_ref().is_some_and(Signer::needs_pinned_connection) {
            let pin = self.tools.pins.fetch_add(1, Ordering::Relaxed);
            options.connection = ConnectionUse::Pinned(pin);
        }
        let follower = match source {
            Source::Request if options.upgrade.is_none() => self.listener.follower(),
            _ => None,
        };
        options.detours.clone_from(&self.detours);
        let mut replays = 0;
        loop {
            let Sealed {
                request,
                problem,
                signed,
            } = self.seal(draft, signer.as_mut());
            let vaulted = self.vault.is_some().then(|| {
                Arc::new(HostGuard {
                    released: self.released.clone(),
                    carried: carried.to_vec(),
                    signed,
                }) as Arc<dyn Guard>
            });
            let kept = self.seal.as_ref().and_then(|seal| seal.guard(source));
            let guards = [vaulted, kept, own.clone()];
            let mut guards: Vec<Arc<dyn Guard>> = guards.into_iter().flatten().collect();
            options.guard = match guards.len() {
                0 | 1 => guards.pop(),
                _ => Some(Arc::new(Guards(guards))),
            };
            if let Some(text) = problem {
                self.warn(item, text);
                signer = None;
            }
            let relay = follower.clone().map(|follower| {
                options.halt = Some(follower.halt());
                let relay = Arc::new(Relay::new(follower, options.follow_redirects));
                options.observer = Some(relay.clone());
                relay
            });
            let sending = self.tools.client.send(request.clone(), &options);
            let result = Box::pin(sending).await;
            let result = match relay {
                Some(relay) => result.or_else(|error| relay.salvage(error)),
                None => result,
            };
            let result: Delivery = match result {
                Ok(exchange) => Ok(Arc::new(exchange)),
                Err(error) => Err(Arc::from(error)),
            };
            let stopped = options.halt.as_ref().is_some_and(|halt| halt.is_stopped());
            let resend = !stopped
                && replays < MAX_REPLAYS
                && self.wants_resend(&request, &result, &mut signer, item);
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
                let text = "could not decompress the body, so the received data is kept as is";
                self.warn(item, format!("{text}: {reason}"));
            }
            if !resend {
                if let Some(follower) = &follower {
                    follower.done();
                }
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
            // This 401 is the target page's; the signed request was accepted.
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
                self.warn(item, format!("could not sign in: {error}"));
                return false;
            }
        }
        // A method-preserving redirect (307, 308) means nobody has handled the request yet.
        let method = &request.method;
        let creates = ["POST", "PATCH"].contains(&&*method.to_ascii_uppercase());
        let is_accepted = is_redirected && creates && last.method != *method;
        if is_accepted {
            let text = format!(
                "the redirect target asks to sign in, but the server already accepted the {method}, so it was not sent again to avoid creating data twice"
            );
            self.warn(item, text);
        }
        !is_accepted
    }

    /// Tells the viewer right away, and keeps it for the request's result.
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
