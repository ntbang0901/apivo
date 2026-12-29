//! What a mock's code needs, read up front from the workspace.

use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
    path::PathBuf,
};

use apivo_core::{Scope, Scopes};
use apivo_store::{MockDoc, Workspace, mock_files_at_run};
use serde::Serialize;
use ts_rs::TS;

use super::matching::Refs;
use crate::plan::Variables;

/// The mock returns 413 for bodies larger than this, whatever the setting.
pub(crate) const HARD_BODY_LIMIT: usize = 200 << 20;
const USUAL_BODY_LIMIT: usize = 5 << 20;
/// An environment variable overrides the body size setting of every mock.
const MAX_BODY_VARIABLE: &str = "MOCK_MAX_BODY";

pub(crate) struct CodePlan {
    pub name: String,
    /// The mock folder.
    pub home: PathBuf,
    /// Code by scenario name.
    pub scripts: HashMap<String, String>,
    pub max_body: usize,
    pub sessions: bool,
    pub refs: Refs,
    pub variables: Variables,
    /// Variables the code can read through `pm`, without secret values.
    pub scopes: Scopes,
    /// Changes when the code has to run again: code files, data files or variable values differ.
    pub fingerprint: u64,
}

/// Addresses declared with `// @endpoint` lines.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CodeEndpoint {
    /// A path relative to the mock folder.
    pub file: String,
    pub line: u32,
    pub method: String,
    pub path: String,
}

fn declared(file: &str, code: &str) -> impl Iterator<Item = CodeEndpoint> {
    code.lines().enumerate().filter_map(move |(at, line)| {
        let rest = line.trim_start().strip_prefix("//")?.trim_start();
        let rest = rest.strip_prefix("@endpoint")?;
        let mut words = rest.split_whitespace();
        let method = words.next()?;
        let path = words.next().filter(|path| path.starts_with('/'))?;
        Some(CodeEndpoint {
            file: file.to_owned(),
            line: u32::try_from(at + 1).ok()?,
            method: method.to_ascii_uppercase(),
            path: path.to_owned(),
        })
    })
}

/// The addresses declared by the scenarios and shared files of the mock.
pub fn endpoints(doc: &MockDoc) -> Vec<CodeEndpoint> {
    let mut all = vec![];
    for scenario in &doc.scenarios {
        if let Some(code) = &scenario.code {
            all.extend(declared(&format!("{}.js", scenario.name), code));
        }
    }
    for helper in doc.helpers.iter().flatten() {
        all.extend(declared(&format!("lib/{}.js", helper.name), &helper.code));
    }
    all
}

/// `5mb`, `200 KB`, `1048576` or `unlimited`, turned into bytes and at most [`HARD_BODY_LIMIT`].
pub fn parse_size(text: &str) -> Option<usize> {
    let text = text.trim().to_ascii_lowercase();
    if text == "unlimited" {
        return Some(HARD_BODY_LIMIT);
    }
    let digits = text.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c.is_whitespace());
    let unit = match text[digits.len()..].trim() {
        "" | "b" => 1,
        "kb" => 1 << 10,
        "mb" => 1 << 20,
        "gb" => 1 << 30,
        _ => return None,
    };
    let number: usize = digits.parse().ok()?;
    Some(number.saturating_mul(unit).min(HARD_BODY_LIMIT))
}

fn public(scope: &Scope, variables: &Variables) -> Scope {
    let mut scope = scope.clone();
    scope.values.retain(|one| !variables.is_secret(&one.key));
    scope
}

impl CodePlan {
    pub fn read(
        files: &Workspace,
        id: &str,
        doc: &MockDoc,
        scopes: &Scopes,
        variables: &Variables,
    ) -> Option<Self> {
        let home = files.get(id).ok()?.path.parent()?.to_owned();
        let scripts: HashMap<String, String> = doc
            .scenarios
            .iter()
            .filter_map(|one| Some((one.name.clone(), one.code.clone()?)))
            .collect();
        let asked =
            apivo_core::env_var(MAX_BODY_VARIABLE).and_then(|value| value.into_string().ok());
        let max_body = asked
            .as_deref()
            .and_then(parse_size)
            .or_else(|| doc.max_body.as_deref().and_then(parse_size))
            .unwrap_or(USUAL_BODY_LIMIT);
        let scopes = Scopes {
            environment: public(&scopes.environment, variables),
            collection: public(&scopes.collection, variables),
            globals: public(&scopes.globals, variables),
            ..Scopes::default()
        };
        let mut hasher = DefaultHasher::new();
        let mut sorted: Vec<_> = scripts.iter().collect();
        sorted.sort();
        sorted.hash(&mut hasher);
        for helper in doc.helpers.iter().flatten() {
            (&helper.name, &helper.code).hash(&mut hasher);
        }
        mock_files_at_run(&home).hash(&mut hasher);
        serde_json::to_string(&scopes).ok().hash(&mut hasher);
        Some(Self {
            name: doc.name.clone(),
            home,
            scripts,
            max_body,
            sessions: doc.sessions,
            refs: Refs::read(files),
            variables: variables.clone(),
            scopes,
            fingerprint: hasher.finish(),
        })
    }
}

#[cfg(test)]
mod tests {
    use apivo_store::{MockDoc, MockScenario};

    use super::{HARD_BODY_LIMIT, endpoints, parse_size};

    #[test]
    fn sizes_are_read_with_their_unit() {
        for (text, bytes) in [
            ("5mb", Some(5 << 20)),
            ("200 KB", Some(200 << 10)),
            ("12", Some(12)),
            ("unlimited", Some(HARD_BODY_LIMIT)),
            ("1gb", Some(HARD_BODY_LIMIT)),
            ("to", None),
            ("", None),
        ] {
            assert_eq!(parse_size(text), bytes, "{text}");
        }
    }

    #[test]
    fn endpoint_comments_are_listed_with_their_line() {
        let code = "// top of file\n// @endpoint get /orders/:id\n  //@endpoint POST /orders\n// @endpoint sai\n";
        let doc = MockDoc {
            scenarios: vec![MockScenario {
                name: "default".into(),
                code: Some(code.into()),
                ..MockScenario::default()
            }],
            ..MockDoc::default()
        };
        let found: Vec<_> = endpoints(&doc)
            .into_iter()
            .map(|one| format!("{}:{} {} {}", one.file, one.line, one.method, one.path))
            .collect();
        assert_eq!(
            found,
            ["default.js:2 GET /orders/:id", "default.js:3 POST /orders"]
        );
    }
}
