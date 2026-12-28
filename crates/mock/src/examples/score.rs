//! Picks the example for a call.

use s1post_store::MockScenario;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    body::{self, Likeness, same_text},
    book::{Endpoint, Example},
    path::{Called, Fit, Path},
};
use crate::{answer::Incoming, plan::Plan};

/// An example considered for a call.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Candidate {
    pub request: String,
    pub example: String,
    /// Request name and example name.
    pub name: String,
    /// Left empty in logs recorded earlier.
    #[serde(default)]
    pub method: String,
    pub path: String,
    /// `null` when ruled out.
    pub score: Option<i32>,
    /// Why it was ruled out or where it differs from the call.
    pub why: Vec<String>,
}

pub(crate) struct Found<'a> {
    pub endpoint: &'a Endpoint,
    pub example: &'a Example,
    pub captured: Vec<(String, String)>,
    /// `null` when picked by name rather than scored.
    pub score: Option<i32>,
    pub pinned: bool,
}

pub(crate) struct Search<'a> {
    pub found: Result<Found<'a>, String>,
    /// The closest examples, best first.
    pub candidates: Vec<Candidate>,
    /// The call matches a request that has no examples yet.
    pub is_bare: bool,
}

/// Number of examples kept for the explanation.
const KEPT: usize = 5;

struct Considered<'a> {
    endpoint: &'a Endpoint,
    example: &'a Example,
    fit: Option<Fit>,
    score: Option<i32>,
    why: Vec<String>,
    /// Larger is closer to the call, for suggestions when no example matches.
    closeness: usize,
}

/// The higher score of the two ways of reading the path.
fn best(paths: &[Path], called: &Called, loose: bool) -> Result<Fit, String> {
    let mut failure = String::new();
    let mut found: Option<Fit> = None;
    for path in paths {
        match path.fit(called, loose) {
            Ok(fit) => {
                if found.as_ref().is_none_or(|old| fit.score > old.score) {
                    found = Some(fit);
                }
            }
            Err(why) => failure = why,
        }
    }
    found.ok_or(failure)
}

fn shared_segments(paths: &[Path], called: &Called) -> usize {
    paths
        .iter()
        .map(|path| {
            let shared = path.segments.iter().zip(&called.segments);
            shared
                .filter(|(mine, theirs)| {
                    let one = Path {
                        segments: vec![(*mine).clone()],
                        trailing: false,
                    };
                    let other = Called {
                        segments: vec![(*theirs).clone()],
                        trailing: false,
                    };
                    one.fit(&other, true).is_ok()
                })
                .count()
                * 2
                + usize::from(path.segments.len() == called.segments.len())
        })
        .max()
        .unwrap_or(0)
}

/// The score of the parameters, and the differences.
fn params(example: &Example, sent: &[(String, String)]) -> (i32, Vec<String>) {
    if example.params.is_empty() && sent.is_empty() {
        return (10, vec![]);
    }
    let mut left: Vec<&(String, String)> = sent.iter().collect();
    let (mut matched, mut total) = (0, 0);
    let mut why = vec![];
    for (name, value) in &example.params {
        total += 1;
        let value = value.as_deref().unwrap_or_default();
        let exact = left
            .iter()
            .position(|(n, sent)| n == name && same_text(value, sent));
        if let Some(at) = exact {
            matched += 1;
            left.swap_remove(at);
        } else if let Some(at) = left.iter().position(|(n, _)| n == name) {
            why.push(format!("parameter {name} has another value"));
            left.swap_remove(at);
        } else {
            why.push(format!("parameter {name} is missing"));
        }
    }
    for (name, _) in left {
        total += 1;
        why.push(format!("parameter {name} is extra"));
    }
    (10 * matched / total.max(1), why)
}

/// The names of headers that must match, from the settings or the call's control header.
fn required_headers(plan: &Plan, call: &Incoming) -> Vec<String> {
    match call.header("x-mock-match-request-headers") {
        Some(list) => list
            .split(',')
            .map(|name| name.trim().to_owned())
            .filter(|name| !name.is_empty())
            .collect(),
        None => plan.matching.headers.clone(),
    }
}

fn consider<'a>(
    plan: &Plan,
    call: &Incoming,
    method: &str,
    called: &Called,
    endpoint: &'a Endpoint,
    example: &'a Example,
) -> Considered<'a> {
    let mut considered = Considered {
        endpoint,
        example,
        fit: None,
        score: None,
        why: vec![],
        closeness: shared_segments(&example.paths, called),
    };
    if example.method != method {
        considered
            .why
            .push(format!("the method is {}", example.method));
        return considered;
    }
    considered.closeness += 1;
    let fit = match best(&example.paths, called, plan.matching.loose) {
        Ok(fit) => fit,
        Err(why) => {
            considered.why.push(why);
            return considered;
        }
    };
    considered.closeness += 100;
    let mut is_dropped = false;
    for name in required_headers(plan, call) {
        let mine = example
            .headers
            .iter()
            .find(|(one, _)| one.eq_ignore_ascii_case(&name));
        let mine = mine.map(|(_, value)| value.as_str());
        let theirs = call.header(&name);
        let same = match (mine, theirs) {
            (Some(mine), Some(theirs)) => {
                same_text(&mine.to_ascii_lowercase(), &theirs.to_ascii_lowercase())
            }
            (mine, theirs) => mine.is_none() && theirs.is_none(),
        };
        if !same {
            is_dropped = true;
            considered.why.push(format!("header {name} differs"));
        }
    }
    let must_match_body = call
        .header("x-mock-match-request-body")
        .map_or(plan.matching.body, |text| {
            text.trim().eq_ignore_ascii_case("true")
        });
    let likeness = body::compare(&example.body, call, &plan.variables);
    let mut bonus = 0;
    if must_match_body {
        if likeness != Likeness::Equal {
            is_dropped = true;
            considered.why.push("the body differs".into());
        }
    } else {
        bonus = match likeness {
            // Without a sent body there is nothing to reward any example with.
            _ if call.body.is_empty() => 0,
            Likeness::Equal => 5,
            Likeness::SameQuery => 3,
            Likeness::Different => 0,
        };
    }
    let sent = call.query_pairs();
    let (points, why) = params(example, &sent);
    considered.why.extend(why);
    if !is_dropped {
        considered.score = Some(fit.score + points + bonus);
    }
    considered.fit = Some(fit);
    considered
}

fn label(endpoint: &Endpoint, example: &Example) -> String {
    if example.name.is_empty() || example.name == endpoint.name {
        endpoint.name.clone()
    } else {
        format!("{} · {}", endpoint.name, example.name)
    }
}

fn candidate(one: &Considered) -> Candidate {
    Candidate {
        request: one.endpoint.request.clone(),
        example: one.example.id.clone(),
        name: label(one.endpoint, one.example),
        method: one.example.method.clone(),
        path: one
            .example
            .paths
            .first()
            .map_or_else(|| "/".into(), Path::shown),
        score: one.score,
        why: one.why.clone(),
    }
}

/// The example name or ID sent in a header. Also accepts the form `<something>-<ID>`.
fn is_named(example: &Example, wanted: &str) -> bool {
    !example.id.is_empty()
        && wanted
            .strip_suffix(&example.id)
            .is_some_and(|before| before.is_empty() || before.ends_with('-'))
}

pub(crate) fn choose<'a>(
    plan: &'a Plan,
    call: &Incoming,
    scenario: Option<&MockScenario>,
) -> Search<'a> {
    let called = Called::new(&call.path);
    let mut method = call.method.to_ascii_uppercase();
    let all = || {
        let endpoints = plan.book.endpoints.iter();
        endpoints.flat_map(|endpoint| endpoint.examples.iter().map(move |one| (endpoint, one)))
    };
    if method == "HEAD" && !all().any(|(_, example)| example.method == "HEAD") {
        method = "GET".into();
    }
    let code = call.header("x-mock-response-code").map(str::trim);
    let fits_code = |example: &Example| code.is_none_or(|code| example.status.to_string() == code);
    let mut considered: Vec<Considered> = all()
        .filter(|(_, example)| fits_code(example))
        .map(|(endpoint, example)| consider(plan, call, &method, &called, endpoint, example))
        .collect();
    considered.sort_by(|a, b| {
        let rank = |one: &Considered| (one.score, one.closeness);
        rank(b)
            .cmp(&rank(a))
            .then_with(|| a.example.id.cmp(&b.example.id))
    });
    let candidates: Vec<Candidate> = considered.iter().take(KEPT).map(candidate).collect();

    let direct = |one: &Considered<'a>, score: Option<i32>, pinned: bool| Found {
        endpoint: one.endpoint,
        example: one.example,
        captured: one
            .fit
            .as_ref()
            .map(|fit| fit.captured.clone())
            .unwrap_or_default(),
        score,
        pinned,
    };

    // Picked by a header, nothing else has to match.
    let by_id = call.header("x-mock-response-id").map(str::trim);
    let by_name = call.header("x-mock-response-name").map(str::trim);
    if by_id.is_some() || by_name.is_some() {
        let wanted = |example: &Example| match by_id {
            Some(id) => is_named(example, id),
            None => by_name == Some(example.name.as_str()),
        };
        let mut matches: Vec<&Considered> = considered
            .iter()
            .filter(|one| wanted(one.example))
            .collect();
        // With several examples of one name, take the one of the right path.
        matches.sort_by_key(|one| std::cmp::Reverse(one.closeness));
        let found = match matches.first() {
            Some(one) => Ok(direct(one, None, false)),
            None => Err(match by_id {
                Some(id) => format!("there is no example with ID \"{id}\""),
                None => format!(
                    "there is no example named \"{}\"",
                    by_name.unwrap_or_default()
                ),
            }),
        };
        return Search {
            found,
            candidates,
            is_bare: false,
        };
    }

    if let Some(one) = scenario.and_then(|scenario| pinned(&considered, scenario)) {
        return Search {
            found: Ok(direct(one, None, true)),
            candidates,
            is_bare: false,
        };
    }

    // The highest score comes first; on a tie the example answering 200, then by ID.
    let top = considered.first().and_then(|one| one.score);
    let winner = top.and_then(|top| {
        let tied = considered.iter().filter(|one| one.score == Some(top));
        let mut tied: Vec<&Considered> = tied.collect();
        tied.sort_by_key(|one| (one.example.status != 200, &one.example.id));
        tied.first().map(|one| direct(one, one.score, false))
    });
    let is_bare = winner.is_none()
        && plan.book.endpoints.iter().any(|endpoint| {
            endpoint.method == method
                && endpoint.examples.is_empty()
                && best(&endpoint.paths, &called, plan.matching.loose).is_ok()
        });
    let found = winner.ok_or_else(|| {
        let asked = format!("{} {}", call.method, call.path);
        if is_bare {
            format!("{asked} is in the collection, but this request has no examples yet")
        } else if let Some(code) = code.filter(|_| considered.is_empty()) {
            format!("there is no example with status {code}")
        } else {
            format!("no example matches {asked}")
        }
    });
    Search {
        found,
        candidates,
        is_bare,
    }
}

/// The example the scenario pins to the request being called. That request is the one whose path matches best,
/// so pinning `/orders/:id` does not take over `/orders/stats` of another request.
fn pinned<'a, 'b>(
    considered: &'b [Considered<'a>],
    scenario: &MockScenario,
) -> Option<&'b Considered<'a>> {
    let fit = |one: &Considered| Some(one.fit.as_ref()?.score);
    let called = considered.iter().filter_map(fit).max()?;
    considered.iter().find(|one| {
        let request = &one.endpoint.request;
        let own = considered
            .iter()
            .filter(|other| other.endpoint.request == *request);
        scenario.pins.get(request) == Some(&one.example.id)
            && one.fit.is_some()
            && own.filter_map(fit).max() == Some(called)
    })
}
