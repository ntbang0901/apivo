use s1post_exchange::{
    Beside, Bundle, Chosen, Format, OptionKind, OptionSpec, Source, Unreadable, decode, top_keys,
};

use crate::{
    collection::{self, Folders, Names, Settings},
    files::{Files, Issue},
    openapi, raml,
    refs::Refs,
    schema::Schemas,
};

pub struct OpenApi;
pub struct Swagger;
pub struct Raml;

/// Mọi đặc tả đều đi qua cùng một mô hình nên có chung các lựa chọn.
const OPTIONS: &[OptionSpec] = &[
    choice("names", &["summary", "operationId", "address"]),
    choice("folders", &["tags", "paths", "none"]),
    SAMPLES,
    OPTIONAL,
    DEPRECATED,
    EXAMPLES,
];
/// RAML không có tag và `operationId`.
const RAML_OPTIONS: &[OptionSpec] = &[
    choice("names", &["summary", "address"]),
    choice("folders", &["paths", "none"]),
    SAMPLES,
    OPTIONAL,
    DEPRECATED,
    EXAMPLES,
];
const SAMPLES: OptionSpec = choice("samples", &["examples", "types"]);
const OPTIONAL: OptionSpec = toggle("optionalParams", false);
const DEPRECATED: OptionSpec = toggle("deprecated", true);
const EXAMPLES: OptionSpec = toggle("examples", true);

/// Giá trị đầu là mặc định.
pub(crate) const fn choice(id: &'static str, values: &'static [&'static str]) -> OptionSpec {
    OptionSpec {
        id,
        kind: OptionKind::Choice {
            default: values[0],
            values,
        },
    }
}

pub(crate) const fn toggle(id: &'static str, default: bool) -> OptionSpec {
    OptionSpec {
        id,
        kind: OptionKind::Toggle { default },
    }
}

impl Format for OpenApi {
    fn id(&self) -> &'static str {
        "openapi"
    }

    fn name(&self) -> &'static str {
        "OpenAPI"
    }

    fn options(&self) -> &'static [OptionSpec] {
        OPTIONS
    }

    fn recognizes(&self, source: &Source) -> bool {
        has_key(source, &["openapi"])
    }

    fn read(
        &self,
        source: &Source,
        options: &Chosen,
        beside: &dyn Beside,
    ) -> Result<Bundle, Unreadable> {
        let files = Files::load(source.bytes, beside)?;
        let version = files.root().string("openapi");
        if !version.starts_with('3') {
            return Err(unknown_version("OpenAPI", version, "3.0, 3.1 và 3.2"));
        }
        import(&files, options, vec![])
    }
}

impl Format for Swagger {
    fn id(&self) -> &'static str {
        "swagger"
    }

    fn name(&self) -> &'static str {
        "Swagger"
    }

    fn options(&self) -> &'static [OptionSpec] {
        OPTIONS
    }

    fn recognizes(&self, source: &Source) -> bool {
        has_key(source, &["swagger", "swaggerVersion"])
    }

    fn read(
        &self,
        source: &Source,
        options: &Chosen,
        beside: &dyn Beside,
    ) -> Result<Bundle, Unreadable> {
        let files = Files::load(source.bytes, beside)?;
        let root = files.root();
        let version = match root.string("swagger") {
            "" => root.string("swaggerVersion"),
            version => version,
        };
        if !version.starts_with('2') {
            return Err(unknown_version("Swagger", version, "2.0"));
        }
        import(&files, options, vec![])
    }
}

impl Format for Raml {
    fn id(&self) -> &'static str {
        "raml"
    }

    fn name(&self) -> &'static str {
        "RAML"
    }

    fn options(&self) -> &'static [OptionSpec] {
        RAML_OPTIONS
    }

    /// Các mảnh như `#%RAML 1.0 DataType` không tự đứng được, nên không nhận là một API.
    fn recognizes(&self, source: &Source) -> bool {
        let head = source.head();
        let first = head.lines().next().unwrap_or_default().trim_end();
        let Some(rest) = first.strip_prefix("#%RAML ") else {
            return false;
        };
        let kind = rest.split_once(' ').map_or("", |(_, kind)| kind.trim());
        matches!(kind, "" | "Overlay" | "Extension")
    }

    fn read(
        &self,
        source: &Source,
        options: &Chosen,
        beside: &dyn Beside,
    ) -> Result<Bundle, Unreadable> {
        let head = source.head();
        let version = head.split_whitespace().nth(1).unwrap_or_default();
        if !matches!(version, "0.8" | "1.0") {
            return Err(unknown_version("RAML", version, "0.8 và 1.0"));
        }
        let mut files = Files::alone(source.bytes, beside)?;
        let issues = raml::convert(&mut files, beside)?;
        import(&files, options, issues)
    }
}

fn unknown_version(name: &str, version: &str, known: &str) -> Unreadable {
    Unreadable::new(match version {
        "" => format!("file không ghi phiên bản {name}, app đọc được {known}"),
        version => format!("app chưa đọc được {name} {version}, chỉ đọc được {known}"),
    })
}

/// `issues` là những chỗ hỏng đã gặp trước đó.
fn import(files: &Files, options: &Chosen, mut issues: Vec<Issue>) -> Result<Bundle, Unreadable> {
    let refs = Refs::new(files);
    let mut api = openapi::read(&refs);
    issues.append(&mut api.issues);
    api.issues = issues;
    if api.operations.is_empty() && api.webhooks.is_empty() {
        let reason = api.issues.first().map(|issue| {
            let place = files.describe(issue.at);
            format!(
                "đặc tả này không có request nào dùng được: {} ({place})",
                issue.text
            )
        });
        let reason = reason.unwrap_or_else(|| "đặc tả này không khai request nào".into());
        return Err(Unreadable::new(reason));
    }
    let settings = Settings {
        names: match options.choice("names") {
            "operationId" => Names::Id,
            "address" => Names::Address,
            _ => Names::Summary,
        },
        folders: match options.choice("folders") {
            "paths" => Folders::Paths,
            "none" => Folders::None,
            _ => Folders::Tags,
        },
        optional: options.toggle("optionalParams"),
        types: options.choice("samples") == "types",
        deprecated: options.toggle("deprecated"),
        examples: options.toggle("examples"),
    };
    Ok(collection::build(&Schemas::new(refs), &api, settings))
}

/// Khóa có thể nằm cuối một file lớn, vì công cụ sinh ra đặc tả hay xếp khóa theo bảng chữ cái.
fn has_key(source: &Source, wanted: &[&str]) -> bool {
    let text = decode(source.bytes);
    if text.trim_start().starts_with('{') {
        let mut keys = top_keys(&text).into_iter();
        return keys.any(|key| wanted.contains(&key));
    }
    text.lines().any(|line| {
        let line = line.trim_start_matches(['"', '\'']);
        wanted.iter().any(|key| {
            let rest = line.strip_prefix(key);
            let rest = rest.map(|rest| rest.trim_start_matches(['"', '\'']).trim_start());
            rest.is_some_and(|rest| rest.starts_with(':'))
        })
    })
}
