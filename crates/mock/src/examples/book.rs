//! The list of addresses and examples of a collection.

use std::collections::HashMap;

use base64::{Engine, engine::general_purpose::STANDARD};
use bytes::Bytes;
use s1post_model::{UrlDef, variable_names};
use s1post_store::{BodyDoc, Doc, ExampleDoc, ExampleRequest, Field, RequestDoc, Workspace};
use serde::Serialize;
use ts_rs::TS;

use super::path::{Called, Path};
use crate::plan::Variables;

/// One request of the collection.
#[derive(Debug)]
pub(crate) struct Endpoint {
    pub request: String,
    pub name: String,
    pub method: String,
    /// The path as the user wrote it, and the path after variable substitution.
    pub paths: Vec<Path>,
    pub examples: Vec<Example>,
}

#[derive(Debug)]
pub(crate) struct Example {
    pub id: String,
    pub name: String,
    pub method: String,
    pub paths: Vec<Path>,
    /// Enabled rows only, variables substituted.
    pub params: Vec<(String, Option<String>)>,
    pub headers: Vec<(String, String)>,
    pub body: BodyDoc,
    pub status: u16,
    pub response_headers: Vec<(String, String)>,
    pub response_body: Bytes,
    pub language: String,
}

#[derive(Debug, Default)]
pub(crate) struct Book {
    pub endpoints: Vec<Endpoint>,
    pub warnings: Vec<String>,
}

/// An address the mock can answer, or will once it has an example.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct EndpointView {
    pub request: String,
    pub name: String,
    pub method: String,
    pub path: String,
    pub examples: Vec<ExampleView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct ExampleView {
    pub id: String,
    pub name: String,
    pub status: u16,
}

impl Book {
    pub fn read(files: &Workspace, collection: &str, variables: &Variables) -> Self {
        let mut book = Self::default();
        book.walk(files, collection, variables);
        book
    }

    fn walk(&mut self, files: &Workspace, id: &str, variables: &Variables) {
        let Ok(entry) = files.get(id) else { return };
        if let Some(problem) = &entry.problem {
            let name = entry.doc.name();
            let reason = &problem.message;
            self.warnings.push(format!(
                "skipped “{name}” because its file could not be read: {reason}"
            ));
        }
        if let Doc::Request(request) = entry.doc.as_ref()
            && entry.problem.is_none()
        {
            let endpoint = endpoint(id, request, variables);
            for example in &request.examples {
                self.warn_secrets(example, request, variables);
            }
            self.endpoints.push(endpoint);
        }
        for child in &entry.children {
            self.walk(files, child, variables);
        }
    }

    fn warn_secrets(&mut self, example: &ExampleDoc, request: &RequestDoc, variables: &Variables) {
        let response = &example.response;
        let headers = response
            .headers
            .iter()
            .filter_map(|one| one.value.as_deref());
        let texts = headers.chain((!response.base64).then_some(response.body.as_str()));
        for name in texts.flat_map(variable_names) {
            if variables.is_secret(name) {
                let example = if example.name.is_empty() {
                    &request.name
                } else {
                    &example.name
                };
                self.warnings.push(format!(
                    "the example “{example}” uses the secret variable {name}, so the mock kept {{{{{name}}}}}"
                ));
            }
        }
        self.warnings.dedup();
    }

    pub fn request_for(&self, method: &str, path: &str) -> Option<&str> {
        let called = Called::new(path.split('?').next().unwrap_or(path));
        let fits = self
            .endpoints
            .iter()
            .filter(|endpoint| endpoint.method.eq_ignore_ascii_case(method))
            .filter_map(|endpoint| {
                let fits = endpoint.paths.iter();
                let score = fits.filter_map(|one| one.fit(&called, false).ok());
                Some((score.map(|fit| fit.score).max()?, endpoint))
            });
        let best = fits.max_by_key(|(score, _)| *score);
        best.map(|(_, endpoint)| endpoint.request.as_str())
    }

    pub fn views(&self) -> Vec<EndpointView> {
        self.endpoints
            .iter()
            .map(|endpoint| EndpointView {
                request: endpoint.request.clone(),
                name: endpoint.name.clone(),
                method: endpoint.method.clone(),
                path: endpoint
                    .paths
                    .first()
                    .map_or_else(|| "/".into(), Path::shown),
                examples: endpoint
                    .examples
                    .iter()
                    .map(|example| ExampleView {
                        id: example.id.clone(),
                        name: example.name.clone(),
                        status: example.status,
                    })
                    .collect(),
            })
            .collect()
    }
}

fn endpoint(id: &str, request: &RequestDoc, variables: &Variables) -> Endpoint {
    let own = ExampleRequest {
        method: request.method.clone(),
        url: request.url.clone(),
        params: request.params.clone(),
        path_params: request.path_params.clone(),
        headers: request.headers.clone(),
        body: request.body.clone(),
    };
    let examples = request
        .examples
        .iter()
        .map(|saved| example(saved, saved.request.as_ref().unwrap_or(&own), variables))
        .collect();
    Endpoint {
        request: id.to_owned(),
        name: request.name.clone(),
        method: method(&request.method),
        paths: paths(&own, variables),
        examples,
    }
}

pub(crate) fn example(
    saved: &ExampleDoc,
    request: &ExampleRequest,
    variables: &Variables,
) -> Example {
    let response = &saved.response;
    let response_body = if response.base64 {
        STANDARD.decode(response.body.trim()).unwrap_or_default()
    } else {
        response.body.clone().into_bytes()
    };
    let in_url = UrlDef::parse(&request.url).query;
    let params = if request.params.is_empty() {
        in_url
            .into_iter()
            .filter(|param| !param.disabled)
            .map(|param| {
                (
                    variables.fill(&param.key),
                    param.value.map(|v| variables.fill(&v)),
                )
            })
            .collect()
    } else {
        rows(&request.params, variables)
    };
    Example {
        id: saved.id.clone(),
        name: saved.name.clone(),
        method: method(&request.method),
        paths: paths(request, variables),
        params,
        headers: rows(&request.headers, variables)
            .into_iter()
            .map(|(name, value)| (name, value.unwrap_or_default()))
            .collect(),
        body: request.body.clone(),
        // Hand-written examples often leave the status code empty.
        status: if response.status == 0 {
            200
        } else {
            response.status
        },
        response_headers: response
            .headers
            .iter()
            .filter(|row| row.enabled && !row.name.trim().is_empty())
            .map(|row| (row.name.clone(), row.value.clone().unwrap_or_default()))
            .collect(),
        response_body: response_body.into(),
        language: response.language.clone(),
    }
}

fn method(text: &str) -> String {
    let text = text.trim();
    if text.is_empty() {
        "GET".into()
    } else {
        text.to_ascii_uppercase()
    }
}

pub(crate) fn rows(rows: &[Field], variables: &Variables) -> Vec<(String, Option<String>)> {
    rows.iter()
        .filter(|row| row.enabled && !row.name.is_empty())
        .map(|row| {
            let value = row.value.as_deref().map(|value| variables.fill(value));
            (variables.fill(&row.name), value)
        })
        .collect()
}

/// Two ways of reading the path: what follows the host exactly as written, and the path after substitution. The
/// latter sees a prefix hidden in the base URL variable, such as `/v2`.
pub(crate) fn paths(request: &ExampleRequest, variables: &Variables) -> Vec<Path> {
    let values: HashMap<&str, String> = request
        .path_params
        .iter()
        .filter(|row| row.enabled)
        .filter_map(|row| Some((row.name.as_str(), variables.fill(row.value.as_deref()?))))
        .filter(|(_, value)| !value.is_empty())
        .collect();
    let read = |url: &str| {
        let segments = UrlDef::parse(url).path.unwrap_or_default();
        Path::new(&segments, |name| values.get(name).cloned())
    };
    let written = read(&request.url);
    let filled = read(&variables.fill(&request.url));
    if written == filled {
        vec![written]
    } else {
        vec![written, filled]
    }
}
