//! Những gì code của một mock cần, đọc sẵn từ workspace.

use std::{
    collections::HashMap,
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
};

use s1post_core::{Scope, Scopes};
use s1post_store::{MockDoc, Workspace};
use serde::Serialize;
use ts_rs::TS;

use super::matching::Refs;
use crate::plan::Variables;

/// Body lớn hơn thế này thì mock trả 413, dù cài đặt là gì.
pub(crate) const HARD_BODY_LIMIT: usize = 200 << 20;
const USUAL_BODY_LIMIT: usize = 5 << 20;
/// Biến môi trường thắng cài đặt cỡ body của mọi mock.
const MAX_BODY_VARIABLE: &str = "S1POST_MOCK_MAX_BODY";

pub(crate) struct CodePlan {
    pub name: String,
    /// Thư mục của mock.
    pub home: PathBuf,
    /// Code theo tên kịch bản.
    pub scripts: HashMap<String, String>,
    pub max_body: usize,
    pub sessions: bool,
    pub refs: Refs,
    pub variables: Variables,
    /// Biến code đọc được qua `pm`, không có giá trị bí mật.
    pub scopes: Scopes,
    /// Đổi khi phải chạy lại code: file code, file dữ liệu hay giá trị biến đã khác.
    pub fingerprint: u64,
}

/// Địa chỉ khai bằng dòng `// @endpoint`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CodeEndpoint {
    /// Đường dẫn tính từ thư mục của mock.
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

/// Địa chỉ mà các kịch bản và file dùng chung của mock khai báo.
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

/// `5mb`, `200 KB`, `1048576` hay `unlimited`, tính ra byte và không quá [`HARD_BODY_LIMIT`].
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

/// Độ dài và giờ sửa của các file mà code đọc nhưng không nằm trong tài liệu mock.
fn hash_files(dir: &Path, into: &mut DefaultHasher) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut found: Vec<_> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let meta = entry.metadata().ok()?;
            Some((entry.path(), meta.len(), meta.modified().ok()?))
        })
        .collect();
    found.sort();
    found.hash(into);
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
        let asked = std::env::var(MAX_BODY_VARIABLE).ok();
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
        hash_files(&home.join("data"), &mut hasher);
        hash_files(&home.with_file_name("_lib"), &mut hasher);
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
    use s1post_store::{MockDoc, MockScenario};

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
        let code = "// đầu file\n// @endpoint get /orders/:id\n  //@endpoint POST /orders\n// @endpoint sai\n";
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
