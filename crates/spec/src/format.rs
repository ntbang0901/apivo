use std::sync::Arc;

use apivo_exchange::{
    Beside, Bundle, Chosen, Format, OptionKind, OptionSpec, Source, Unreadable, decode, top_keys,
};
use apivo_store::{CollectionSpec, Doc};
use serde_json::{Map, Value};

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

/// Every spec goes through the same model, so they share these options.
const OPTIONS: &[OptionSpec] = &[
    choice("names", &["summary", "operationId", "address"]),
    choice("folders", &["tags", "paths", "none"]),
    SAMPLES,
    OPTIONAL,
    DEPRECATED,
    EXAMPLES,
];
/// RAML has no tags and no `operationId`.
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

/// The first value is the default.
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
            return Err(unknown_version("OpenAPI", version, "3.0, 3.1 and 3.2"));
        }
        import(&files, options, vec![], true)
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
        import(&files, options, vec![], true)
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

    /// Fragments such as `#%RAML 1.0 DataType` do not stand alone, so they are not accepted as an API.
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
            return Err(unknown_version("RAML", version, "0.8 and 1.0"));
        }
        let mut files = Files::alone(source.bytes, beside)?;
        let issues = raml::convert(&mut files, beside)?;
        import(&files, options, issues, false)
    }
}

/// What tells one version of a document, referenced files included, from another. `None` when it
/// cannot be read.
pub fn fingerprint(bytes: &[u8], beside: &dyn Beside) -> Option<String> {
    Files::load(bytes, beside)
        .ok()
        .map(|files| files.fingerprint())
}

fn unknown_version(name: &str, version: &str, known: &str) -> Unreadable {
    Unreadable::new(match version {
        "" => format!("the file does not state a {name} version; the app reads {known}"),
        version => format!("{name} {version} is not supported yet; the app reads {known}"),
    })
}

/// The import options that are not the default, to read the same document the same way again.
fn changed_options(options: &Chosen) -> Map<String, Value> {
    OPTIONS
        .iter()
        .filter_map(|one| {
            let value = match one.kind {
                OptionKind::Toggle { default } => {
                    let chosen = options.toggle(one.id);
                    (chosen != default).then(|| Value::from(chosen))
                }
                OptionKind::Choice { default, .. } => {
                    let chosen = options.choice(one.id);
                    (chosen != default).then(|| Value::from(chosen))
                }
                _ => None,
            };
            Some((one.id.to_owned(), value?))
        })
        .collect()
}

/// `issues` are the problems met earlier. `marks` records where each item came from, so the
/// collection can later be compared with a newer document.
fn import(
    files: &Files,
    options: &Chosen,
    mut issues: Vec<Issue>,
    marks: bool,
) -> Result<Bundle, Unreadable> {
    let refs = Refs::new(files);
    let mut api = openapi::read(&refs);
    issues.append(&mut api.issues);
    api.issues = issues;
    if api.operations.is_empty() && api.webhooks.is_empty() {
        let reason = api.issues.first().map(|issue| {
            let place = files.describe(issue.at);
            format!("this spec has no usable request: {} ({place})", issue.text)
        });
        let reason = reason.unwrap_or_else(|| "this spec declares no requests".into());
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
        marks,
    };
    let mut bundle = collection::build(&Schemas::new(refs), &api, settings);
    if marks
        && let Some(tree) = bundle.collections.first_mut()
        && let Doc::Collection(doc) = Arc::make_mut(&mut tree.doc)
    {
        let server = doc.variables.iter().find(|one| one.name == "baseUrl");
        let server = server.and_then(|one| one.value.as_ref()?.as_str());
        CollectionSpec {
            options: changed_options(options),
            hash: files.fingerprint(),
            servers: server.unwrap_or_default().to_owned(),
            ..CollectionSpec::default()
        }
        .put(&mut doc.extra);
    }
    Ok(bundle)
}

/// The key may sit at the end of a large file, since spec generators often sort keys alphabetically.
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
