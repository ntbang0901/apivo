//! `pm.mock.matchRequest` and `pm.mock.sendExample`: finds a saved request or example the way code names
//! it, then compares the incoming call with it.

use std::{collections::HashMap, sync::Arc};

use s1post_model::UrlDef;
use s1post_store::{BodyKind, Doc, ExampleDoc, ExampleRequest, RequestDoc, Workspace};
use serde_json::Value;

use crate::{
    answer::Incoming,
    examples::{
        body::{Likeness, compare, decoded, parse_open, same_text},
        path::{Called, Path, Segment},
        paths, rows,
    },
    plan::Variables,
};

struct Known {
    id: String,
    /// Names from the collection down, separated by `/`.
    path: String,
    doc: Arc<Doc>,
}

/// Every request of the workspace, captured when the mock is read.
#[derive(Default)]
pub(crate) struct Refs(Vec<Known>);

/// `short` is the first eight characters of `id`. Any shorter and any name with a `#` could clash.
fn is_short(id: &str, short: &str) -> bool {
    id == short || (short.len() == 8 && id.starts_with(short))
}

impl Refs {
    pub fn read(files: &Workspace) -> Self {
        let mut all = Self::default();
        for collection in files.collections() {
            all.walk(files, collection, "");
        }
        all
    }

    fn walk(&mut self, files: &Workspace, id: &str, parent: &str) {
        let Ok(entry) = files.get(id) else { return };
        let path = match parent {
            "" => entry.doc.name().to_owned(),
            parent => format!("{parent}/{}", entry.doc.name()),
        };
        for child in &entry.children {
            self.walk(files, child, &path);
        }
        if entry.problem.is_none() && matches!(entry.doc.as_ref(), Doc::Request(_)) {
            self.0.push(Known {
                id: id.to_owned(),
                path,
                doc: entry.doc.clone(),
            });
        }
    }

    fn requests(&self) -> impl Iterator<Item = (&Known, &RequestDoc)> {
        self.0.iter().filter_map(|known| match known.doc.as_ref() {
            Doc::Request(request) => Some((known, request.as_ref())),
            _ => None,
        })
    }

    /// A request by ID, `Name #a1b2c3d4` or name path. Appending `/example name` points at its example; an
    /// example can also be named directly by ID or `Name #a1b2c3d4`.
    fn find(&self, reference: &str) -> Result<(&str, &RequestDoc, Option<&ExampleDoc>), String> {
        for (known, request) in self.requests() {
            if known.id == reference || known.path == reference {
                return Ok((&known.id, request, None));
            }
        }
        for (known, request) in self.requests() {
            let under = reference
                .strip_prefix(&known.path)
                .and_then(|rest| rest.strip_prefix('/'));
            let mut examples = request.examples.iter();
            let found =
                examples.find(|one| one.id == reference || under == Some(one.name.as_str()));
            if let Some(example) = found {
                return Ok((&known.id, request, Some(example)));
            }
        }
        // The name in front is only for reading: the ID stays right after a rename.
        for (at, _) in reference.match_indices(" #") {
            let rest = &reference[at + 2..];
            let (id, example) = match rest.split_once('/') {
                Some((id, example)) => (id, Some(example)),
                None => (rest, None),
            };
            let mut requests = self.requests();
            if let Some((known, request)) = requests.find(|(known, _)| is_short(&known.id, id)) {
                let Some(name) = example else {
                    return Ok((&known.id, request, None));
                };
                let found = request.examples.iter().find(|one| one.name == name);
                let found = found.ok_or_else(|| {
                    format!("the request \"{}\" has no example \"{name}\"", request.name)
                })?;
                return Ok((&known.id, request, Some(found)));
            }
            for (known, request) in self.requests().filter(|_| example.is_none()) {
                let mut examples = request.examples.iter();
                if let Some(found) = examples.find(|one| is_short(&one.id, id)) {
                    return Ok((&known.id, request, Some(found)));
                }
            }
        }
        Err(format!(
            "there is no request or example \"{reference}\" in the workspace"
        ))
    }

    /// The example `sendExample` returns, with its request.
    pub fn example(&self, reference: &str) -> Result<(&str, &RequestDoc, &ExampleDoc), String> {
        match self.find(reference)? {
            (id, request, Some(example)) => Ok((id, request, example)),
            (id, request, None) => match request.examples.as_slice() {
                [only] => Ok((id, request, only)),
                [] => Err(format!("the request \"{reference}\" has no examples yet")),
                _ => Err(format!(
                    "the request \"{reference}\" has several examples; append an example name, for instance \"{reference}/{}\"",
                    request.examples[0].name
                )),
            },
        }
    }

    /// Whether `call` matches the named request. Headers are not compared.
    pub fn matches(
        &self,
        reference: &str,
        call: &Incoming,
        variables: &Variables,
    ) -> Result<bool, String> {
        let (_, request, example) = self.find(reference)?;
        let saved = match example.and_then(|example| example.request.as_ref()) {
            Some(saved) => saved.clone(),
            None => saved_request(request),
        };
        let method = saved.method.trim();
        let method = if method.is_empty() { "GET" } else { method };
        Ok(method.eq_ignore_ascii_case(&call.method)
            && same_path(&saved, &call.path, variables)
            && same_query(&saved, call, variables)
            && same_body(&saved, call, variables))
    }
}

pub(crate) fn saved_request(request: &RequestDoc) -> ExampleRequest {
    ExampleRequest {
        method: request.method.clone(),
        url: request.url.clone(),
        params: request.params.clone(),
        path_params: request.path_params.clone(),
        headers: request.headers.clone(),
        body: request.body.clone(),
    }
}

fn same_path(saved: &ExampleRequest, path: &str, variables: &Variables) -> bool {
    let called = Called::new(path);
    let fits = |path: &Path| {
        path.segments.len() == called.segments.len()
            && path
                .segments
                .iter()
                .zip(&called.segments)
                .all(|(mine, theirs)| match mine {
                    Segment::Exact(mine) => mine == theirs,
                    Segment::Param { .. } => !theirs.is_empty(),
                    Segment::Open { text, .. } => same_text(&variables.fill(text), theirs),
                })
    };
    paths(saved, variables).iter().any(fits)
}

/// Every saved key has to be in the call. A repeated key takes the last value.
fn same_query(saved: &ExampleRequest, call: &Incoming, variables: &Variables) -> bool {
    let mine: HashMap<String, Option<String>> = if saved.params.is_empty() {
        let query = UrlDef::parse(&saved.url).query.into_iter();
        query
            .filter(|param| !param.disabled)
            .map(|param| {
                let value = param.value.map(|value| variables.fill(&value));
                (variables.fill(&param.key), value)
            })
            .collect()
    } else {
        rows(&saved.params, variables).into_iter().collect()
    };
    let theirs: HashMap<String, String> = call.query_pairs().into_iter().collect();
    // Saved text is read the way the server reads it when sent.
    mine.iter().all(|(key, value)| {
        theirs.get(&decoded(key)).is_some_and(|sent| {
            value
                .as_ref()
                .is_none_or(|value| same_text(&decoded(value), sent))
        })
    })
}

fn is_variable(value: &Value) -> bool {
    let name = value.as_str().and_then(|text| {
        text.strip_prefix("{{")
            .and_then(|rest| rest.strip_suffix("}}"))
    });
    name.is_some_and(|name| !name.contains("{{"))
}

fn fits(saved: &Value, sent: &Value) -> bool {
    match (saved, sent) {
        _ if is_variable(saved) => true,
        (Value::String(saved), Value::String(sent)) => same_text(saved, sent),
        (Value::Object(saved), Value::Object(sent)) => {
            saved.len() == sent.len()
                && saved
                    .iter()
                    .all(|(key, value)| sent.get(key).is_some_and(|sent| fits(value, sent)))
        }
        (Value::Array(saved), Value::Array(sent)) => {
            saved.len() == sent.len() && saved.iter().zip(sent).all(|(a, b)| fits(a, b))
        }
        // `1` and `1.0` are one number, while two large integers must keep all digits.
        (Value::Number(a), Value::Number(b)) if a.is_f64() || b.is_f64() => {
            a.as_f64() == b.as_f64()
        }
        _ => saved == sent,
    }
}

fn all_variables(saved: &Value) -> bool {
    match saved {
        Value::Object(map) => !map.is_empty() && map.values().all(all_variables),
        Value::Array(list) => !list.is_empty() && list.iter().all(all_variables),
        other => is_variable(other),
    }
}

fn same_body(saved: &ExampleRequest, call: &Incoming, variables: &Variables) -> bool {
    let body = &saved.body;
    match body.kind {
        BodyKind::None => true,
        BodyKind::GraphQl => compare(body, call, variables) == Likeness::Equal,
        BodyKind::Json if body.text.trim().is_empty() => true,
        BodyKind::Json => {
            let Some(mine) = parse_open(&variables.fill(&body.text)) else {
                return false;
            };
            if call.body.is_empty() {
                return all_variables(&mine);
            }
            serde_json::from_slice(&call.body).is_ok_and(|sent| fits(&mine, &sent))
        }
        _ => false,
    }
}
