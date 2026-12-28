//! `{{$response('Sign in', '$.token')}}`: reads part of another request's response, sending that
//! request when the user allows it.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, SystemTime},
};

use s1post_core::{Exchange, Headers, Scopes, charset};
use s1post_dynamic::expression::{Resend, ResponseRef};
use s1post_inspect::{Origins, jsonpath};
use serde::de::IgnoredAny;
use serde_json::{Deserializer, Value};

use crate::{
    event::{ItemOutcome, ItemReport},
    item::{Finished, Turn},
    plan::{ItemInfo, Step},
    saved::Errand,
    session::Session,
};

/// A JSONPath pointing at one place finishes almost instantly; longer than this is a runaway expression.
const LIMIT: Duration = Duration::from_secs(2);

/// The latest response of a request, enough to read a part of it.
#[derive(Clone, Debug)]
pub struct Answer {
    pub at: SystemTime,
    pub status: u16,
    pub headers: Headers,
    pub body: String,
}

impl Answer {
    pub fn of(at: SystemTime, exchange: &Exchange) -> Self {
        let response = exchange.response();
        let charset = response.headers.get("content-type").and_then(charset);
        Self {
            at,
            status: response.status,
            headers: response.headers.clone(),
            body: s1post_script::decode_text(&response.body, charset.unwrap_or_default())
                .into_owned(),
        }
    }

    /// `name` is only used in error messages.
    pub fn read(&self, path: &str, name: &str) -> Result<String, String> {
        if path.is_empty() {
            return Ok(self.body.clone());
        }
        if let Some(header) = path.strip_prefix("header:") {
            let value = self.headers.get(header.trim()).map(ToString::to_string);
            return value
                .ok_or_else(|| format!("the response of {name} has no {} header", header.trim()));
        }
        let found = jsonpath::filter(&self.body, path, LIMIT).map_err(|error| {
            format!(
                "could not read {path} in the response of {name}: {}",
                error.message
            )
        })?;
        let nothing = || {
            format!(
                "the response of {name} (status {}) has nothing at {path}",
                self.status
            )
        };
        if found.count == 0 {
            return Err(nothing());
        }
        let text = match found.origins {
            Some(Origins::List(places)) => {
                let rest = &self.body[places.first().copied().ok_or_else(nothing)?..];
                let mut values = Deserializer::from_str(rest).into_iter::<IgnoredAny>();
                values.next();
                rest[..values.byte_offset()].to_owned()
            }
            _ => found.text,
        };
        // A string loses its quotes; numbers and objects stay exactly as the server sent them.
        Ok(match serde_json::from_str(&text) {
            Ok(Value::String(value)) => value,
            _ => text,
        })
    }
}

/// Responses of requests sent on behalf, shared by all threads of a run, by ID.
#[derive(Default)]
pub(crate) struct Fetched(Mutex<HashMap<String, Seat>>);

/// The sending thread holds this lock. Another needing the same response waits and shares it instead of
/// signing in again.
type Seat = Arc<tokio::sync::Mutex<Option<Answer>>>;

impl Fetched {
    fn seat(&self, id: &str) -> Seat {
        let mut seats = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        seats.entry(id.to_owned()).or_default().clone()
    }
}

impl Session {
    /// Position in `steps` of the named request. `None` when it is not in this collection.
    fn named(&self, key: &str) -> Result<Option<usize>, String> {
        pick(key, self.steps.iter().map(|step| &*step.info))
    }

    fn remembered(&self, at: usize) -> Option<Answer> {
        let answers = self.answers.lock();
        let answers = answers.unwrap_or_else(PoisonError::into_inner);
        let (at, exchange) = answers.get(&at)?;
        Some(Answer::of(*at, exchange))
    }

    pub fn remember(&self, step: &Step, exchange: &Arc<Exchange>) {
        let answers = self.answers.lock();
        let mut answers = answers.unwrap_or_else(PoisonError::into_inner);
        answers.insert(step.info.index, (SystemTime::now(), exchange.clone()));
    }

    /// Also returns the result of the request that had to be sent, if any.
    pub async fn respond(
        self: &Arc<Self>,
        wanted: &ResponseRef,
        turn: &Turn,
        scopes: &Scopes,
    ) -> (Result<String, String>, Option<Finished>) {
        let mut sent = None;
        let answer = self.answer(wanted, turn, scopes, &mut sent).await;
        let name = plain_name(&wanted.request);
        (
            answer.and_then(|answer| answer.read(&wanted.path, name)),
            sent,
        )
    }

    async fn answer(
        self: &Arc<Self>,
        wanted: &ResponseRef,
        turn: &Turn,
        scopes: &Scopes,
        sent: &mut Option<Finished>,
    ) -> Result<Answer, String> {
        let key = wanted.request.as_str();
        let name = plain_name(key);
        let at = self.named(key)?;
        let id = at.map_or(key, |at| self.steps[at].info.id.as_str());
        let is_fresh = |answer: &Answer| match wanted.resend {
            Resend::Never | Resend::Missing => true,
            Resend::Older(seconds) => {
                let age = answer.at.elapsed().unwrap_or_default();
                age.as_secs() < seconds
            }
            Resend::Always => false,
        };
        // This iteration's response wins: an order created in another iteration is not its own.
        let own = at.and_then(|at| self.remembered(at));
        if let Some(answer) = own.filter(is_fresh) {
            return Ok(answer);
        }
        // Only the outermost request waits for another thread. If requests sent on behalf waited too, two
        // threads could each hold what the other needs.
        let can_wait = turn.errand.waiting.len() == 1 && wanted.resend != Resend::Always;
        let seat = self.fetched.seat(id);
        let mut seat = match can_wait {
            true => Some(seat.lock().await),
            false => None,
        };
        let shared = seat.as_deref().cloned().flatten();
        let mut latest = shared.filter(is_fresh);
        if latest.is_none()
            && let Some(saved) = &self.saved_requests
        {
            latest = saved.latest(id).await?.filter(is_fresh);
        }
        if let Some(answer) = latest {
            return Ok(answer);
        }
        if self.preview {
            return Err(match wanted.resend {
                Resend::Never => none_of(name),
                _ => format!("when really sent, the app sends {name} first to get this value"),
            });
        }
        if wanted.resend == Resend::Never {
            return Err(format!(
                "{}. Send that request first, or add 'auto' at the end of $response to have the app send it",
                none_of(name)
            ));
        }
        turn.errand.may_grow()?;
        let answer = match at {
            Some(at) => self.fetch(at, turn, scopes, sent).await?,
            None => self.fetch_elsewhere(key, turn).await?,
        };
        if let Some(seat) = &mut seat {
            **seat = Some(answer.clone());
        }
        Ok(answer)
    }

    async fn fetch(
        self: &Arc<Self>,
        at: usize,
        turn: &Turn,
        scopes: &Scopes,
        sent: &mut Option<Finished>,
    ) -> Result<Answer, String> {
        let step = &self.steps[at];
        let name = &step.info.name;
        if turn.errand.waiting.contains(&step.info.id) {
            return Err(format!(
                "{name} needs the response of the request waiting for it, so neither can be sent first"
            ));
        }
        let mut turn = turn.inside(&step.info);
        turn.errand.for_token = false;
        let finished = Box::pin(self.perform(step, turn, scopes.clone())).await;
        let answer = answered(&finished.report, name);
        *sent = Some(finished);
        answer
    }

    /// The request is not in the running collection.
    async fn fetch_elsewhere(&self, key: &str, turn: &Turn) -> Result<Answer, String> {
        let name = plain_name(key);
        let Some(saved) = &self.saved_requests else {
            return Err(format!("no request in this collection is named \"{name}\""));
        };
        let errand = Errand {
            for_token: false,
            clock: Some(self.scripts.clock()),
            ..turn.errand.clone()
        };
        answered(&*saved.send(key, errand).await?, name)
    }
}

/// The result of the request that had to be sent first.
fn answered(report: &ItemReport, name: &str) -> Result<Answer, String> {
    match &report.outcome {
        ItemOutcome::Answered(exchange) => Ok(Answer::of(SystemTime::now(), exchange)),
        ItemOutcome::NotSent(reason) => Err(format!("tried to send {name} first, but {reason}")),
        ItemOutcome::Failed(error) => Err(format!("tried to send {name} first, but {error}")),
        ItemOutcome::Skipped | ItemOutcome::Called(_) | ItemOutcome::Preview { .. } => {
            Err(format!("the script of {name} skipped that send"))
        }
    }
}

/// Drops the `#start-of-ID` suffix the app's picker adds.
pub fn plain_name(key: &str) -> &str {
    split_key(key).map_or(key, |(name, _)| name)
}

/// Splits `Sign in #0198c5a2` into name and ID prefix.
pub fn split_key(key: &str) -> Option<(&str, &str)> {
    let (name, id) = key.rsplit_once(" #")?;
    let is_id = id.len() >= 6 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    is_id.then_some((name, id))
}

fn none_of(name: &str) -> String {
    format!("there is no response of {name} yet in the current environment")
}

/// ID beats name, since names change. Repeated names are not guessed: taking another request's token is
/// harder to notice than an error.
pub(crate) fn pick<'a>(
    key: &str,
    items: impl Iterator<Item = &'a ItemInfo> + Clone,
) -> Result<Option<usize>, String> {
    let find = |matches: &dyn Fn(&ItemInfo) -> bool| -> Vec<usize> {
        let found = items.clone().filter(|info| matches(info));
        found.map(|info| info.index).collect()
    };
    if let Some(at) = find(&|info| info.id == key).first() {
        return Ok(Some(*at));
    }
    let mut name = key;
    if let Some((plain, id)) = split_key(key) {
        if let [only] = find(&|info| info.id.starts_with(id))[..] {
            return Ok(Some(only));
        }
        name = plain;
    }
    match find(&|info| info.name == name)[..] {
        [] => Ok(None),
        [only] => Ok(Some(only)),
        _ => Err(format!(
            "several requests are named \"{name}\". Choose again with the response picker to point at one"
        )),
    }
}
