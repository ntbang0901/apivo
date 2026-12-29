//! Scripts nobody has reviewed run sealed: they see `•••` where a secret would be, cannot open the
//! vault, and send only to addresses the person already uses.

use std::{collections::HashSet, fmt, sync::Arc};

use apivo_core::{Auth, Request, Scope, Scopes, WireUrl};
use apivo_http::{Barred, Guard};
use apivo_model::RequestDef;
use apivo_script::{COVERED, CookieView, ResponseView, Veil};
use serde_json::{Map, Value, json};

use crate::{
    event::Source,
    redact::{MASK, Redactor, is_secret_name},
    vault::Released,
};

/// Which scripts run sealed, and where their own requests may go.
pub trait Seal: fmt::Debug + Send + Sync {
    fn covers(&self, source: &str) -> bool;
    /// Whether a sealed script may itself send this.
    fn lets(&self, method: &str, url: &WireUrl) -> bool;
    /// Asked before every request of the run goes out, redirects included.
    fn guard(&self, _source: Source) -> Option<Arc<dyn Guard>> {
        None
    }
}

/// Covers every secret known at the moment a sealed script starts.
#[derive(Debug)]
pub(crate) struct Cover {
    redactor: Redactor,
    /// Variables addresses and methods are written with. A sealed script changing one would send the
    /// user's own next request elsewhere, or turn a read into a change.
    addresses: HashSet<String>,
    released: Arc<Released>,
}

impl Cover {
    pub fn new(
        scopes: &Scopes,
        request: &RequestDef,
        inherited: Option<&Auth>,
        released: Arc<Released>,
        targets: impl Iterator<Item = String>,
    ) -> Self {
        let mut redactor = Redactor::new();
        if let Some(auth) = inherited {
            redactor.learn_auth(auth);
        }
        redactor.learn_request(request);
        redactor.learn(scopes);
        Self {
            redactor,
            addresses: address_names(targets, scopes),
            released,
        }
    }

    pub fn text(&self, text: &str) -> String {
        let vaulted = match self.released.masked(Value::String(text.to_owned())) {
            Value::String(masked) => masked,
            _ => text.to_owned(),
        };
        let shown = self.redactor.known(&vaulted);
        if *shown == *text {
            return text.to_owned();
        }
        shown.replace(MASK, COVERED)
    }

    /// The request as v2.1 JSON.
    pub fn request(&self, value: &Value) -> Value {
        match value {
            Value::String(text) => Value::String(self.text(text)),
            Value::Array(items) => items.iter().map(|item| self.request(item)).collect(),
            Value::Object(fields) => {
                let named = fields.get("key").and_then(Value::as_str);
                let is_secret = named.is_some_and(is_login_field);
                let cover = |(name, value): (&String, &Value)| {
                    let typed = value.as_str().filter(|text| !is_template(text));
                    let shown = match typed {
                        Some(text) if is_secret && name == "value" && !text.is_empty() => {
                            Value::String(COVERED.to_owned())
                        }
                        _ => self.request(value),
                    };
                    (name.clone(), shown)
                };
                Value::Object(fields.iter().map(cover).collect::<Map<_, _>>())
            }
            other => other.clone(),
        }
    }

    pub fn response(&self, mut response: ResponseView) -> ResponseView {
        let body = match std::str::from_utf8(&response.body) {
            Ok(text) => self.text(text).into_bytes(),
            Err(_) if self.redactor.is_in(&response.body) => vec![],
            Err(_) => response.body.to_vec(),
        };
        response.body = body.into();
        response.headers = response
            .headers
            .iter()
            .map(|header| {
                let value = match header.name.to_ascii_lowercase().as_str() {
                    "set-cookie" => cover_cookie(&header.value),
                    _ => self.text(&header.value),
                };
                (header.name.clone(), value)
            })
            .collect();
        response
    }

    /// Cookies are sign-ins, so a sealed script sees none of their values.
    pub fn cookies(&self, mut cookies: Vec<CookieView>) -> Vec<CookieView> {
        for cookie in &mut cookies {
            if !cookie.value.is_empty() {
                cookie.value = COVERED.to_owned();
            }
        }
        cookies
    }
}

/// The variables named in `urls`, and those their values name.
fn address_names(urls: impl Iterator<Item = String>, scopes: &Scopes) -> HashSet<String> {
    fn named(text: &str, into: &mut Vec<String>) {
        for part in text.split("{{").skip(1) {
            if let Some((name, _)) = part.split_once("}}") {
                into.push(name.trim().to_owned());
            }
        }
    }
    let mut wanted = vec![];
    urls.for_each(|url| named(&url, &mut wanted));
    let all = [
        &scopes.local,
        &scopes.data,
        &scopes.environment,
        &scopes.collection,
        &scopes.globals,
    ];
    let mut found = HashSet::new();
    while let Some(name) = wanted.pop() {
        if found.insert(name.clone()) {
            for scope in all {
                if let Some(Value::String(value)) = scope.get(&name) {
                    named(value, &mut wanted);
                }
            }
        }
    }
    found
}

impl Veil for Cover {
    fn keeps(&self, name: &str) -> bool {
        self.addresses.contains(name)
    }

    fn hide(&self, scope: &mut Scope) {
        for variable in &mut scope.values {
            let is_secret =
                variable.kind.as_deref() == Some("secret") || is_secret_name(&variable.key);
            match &variable.value {
                Value::Null => {}
                Value::String(text) if text.is_empty() || is_template(text) => {}
                _ if is_secret => variable.value = Value::String(COVERED.to_owned()),
                Value::String(text) => variable.value = Value::String(self.text(text)),
                _ => {}
            }
        }
    }
}

fn is_template(text: &str) -> bool {
    let text = text.trim();
    let bare = text.split_once(' ').map_or(text, |(_, rest)| rest.trim());
    bare.starts_with("{{") && bare.ends_with("}}")
}

/// Headers and fields that carry a sign-in whatever their value looks like.
fn is_login_field(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name == "authorization" || name == "cookie" || is_secret_name(&name)
}

fn cover_cookie(line: &str) -> String {
    let (pair, rest) = line.split_at(line.find(';').unwrap_or(line.len()));
    let name = pair.split_once('=').map_or(pair, |(name, _)| name);
    format!("{name}={COVERED}{rest}")
}

/// What a sealed script gave back, with every part it left alone as it really was.
pub(crate) fn uncover(real: &Value, shown: &Value, given: Value) -> Value {
    if given == *shown {
        return real.clone();
    }
    match (real, shown, given) {
        (Value::Object(real), Value::Object(shown), Value::Object(given)) => {
            let restore = |(name, value): (String, Value)| {
                let value = match (real.get(&name), shown.get(&name)) {
                    (Some(real), Some(shown)) => uncover(real, shown, value),
                    _ => value,
                };
                (name, value)
            };
            Value::Object(given.into_iter().map(restore).collect())
        }
        (Value::Array(real), Value::Array(shown), Value::Array(given)) => {
            let same_length = given.len() == shown.len() && real.len() == shown.len();
            let restore = |(at, value): (usize, Value)| {
                if same_length {
                    return uncover(&real[at], &shown[at], value);
                }
                // Rows were added or removed: a row still looking as shown is the same row.
                let kept = shown.iter().position(|row| *row == value);
                kept.and_then(|at| real.get(at).cloned()).unwrap_or(value)
            };
            given.into_iter().enumerate().map(restore).collect()
        }
        (_, _, given) => given,
    }
}

/// Puts back the method and the server of a request a sealed script tried to change. `true` when it
/// did.
pub(crate) fn keep_target(real: &Value, given: &mut Value) -> bool {
    let server = |request: &Value| {
        let url = RequestDef::from_value(&json!({ "url": request["url"] }));
        url.ok()
            .map(|def| (def.url.protocol, def.url.auth, def.url.host, def.url.port))
    };
    let mut changed = false;
    if given["method"] != real["method"] {
        given["method"] = real["method"].clone();
        changed = true;
    }
    if given["url"] != real["url"] && server(given) != server(real) {
        given["url"] = real["url"].clone();
        changed = true;
    }
    changed
}

/// Holds what a sealed script sends itself, and the redirects, to what its seal lets through.
pub(crate) struct SealGuard(pub Arc<dyn Seal>);

impl Guard for SealGuard {
    fn check(&self, request: &mut Request, _: bool) -> Result<Option<String>, Barred> {
        match self.0.lets(&request.method, &request.url) {
            true => Ok(None),
            false => Err(Barred {
                secret: String::new(),
                host: format!("{} {}", request.method, request.url.host_header()),
                redirected: true,
            }),
        }
    }
}

/// Several doorkeepers, each with its own say.
pub(crate) struct Guards(pub Vec<Arc<dyn Guard>>);

impl Guard for Guards {
    fn check(&self, request: &mut Request, redirected: bool) -> Result<Option<String>, Barred> {
        let mut notices = vec![];
        for guard in &self.0 {
            notices.extend(guard.check(request, redirected)?);
        }
        Ok((!notices.is_empty()).then(|| notices.join("\n")))
    }
}
