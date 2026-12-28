//! `.http` and `.rest` files of JetBrains HTTP Client and VS Code REST Client, with their environment files.

mod auth;
mod body;
mod generators;
mod parse;
mod request;
mod variables;

use std::sync::Arc;

use s1post_model::parse_dotenv;
use s1post_store::{CollectionDoc, Doc, EnvironmentDoc, Tree, VariableDoc};
use serde_json::Value;

use crate::{Beside, Bundle, Chosen, Format, Source, Unreadable, foreign, text::decode};
use variables::{Names, id_of};

const PUBLIC: &str = "http-client.env.json";
const PRIVATE: &str = "http-client.private.env.json";
/// Variables shared by every REST Client environment.
const SHARED: &str = "$shared";

pub struct HttpFile;

impl Format for HttpFile {
    fn id(&self) -> &'static str {
        "http-file"
    }

    fn name(&self) -> &'static str {
        ".http"
    }

    fn recognizes(&self, source: &Source) -> bool {
        let name = source.name.to_ascii_lowercase();
        if name.is_empty() {
            return looks_like_requests(&source.head());
        }
        name.ends_with(".http") || name.ends_with(".rest") || name == PUBLIC || name == PRIVATE
    }

    fn read(&self, source: &Source, _: &Chosen, beside: &dyn Beside) -> Result<Bundle, Unreadable> {
        let mut bundle = Bundle::default();
        match source.name {
            PUBLIC => {
                let private = beside.read(PRIVATE).ok();
                environments(Some(source.bytes), private.as_deref(), &mut bundle)?;
            }
            PRIVATE => environments(None, Some(source.bytes), &mut bundle)?,
            name => requests(name, source.bytes, beside, &mut bundle)?,
        }
        foreign::unique_notes(&mut bundle);
        Ok(bundle)
    }
}

/// Pasted text must start with a request line, after comments and variables.
fn looks_like_requests(text: &str) -> bool {
    let first = text.lines().map(str::trim).find(|line| {
        !line.is_empty() && !["#", "//", "@"].iter().any(|start| line.starts_with(start))
    });
    let Some(first) = first else { return false };
    let (method, url) = request::request_line(first);
    let schemes: &[&str] = match method {
        "WEBSOCKET" => &["ws://", "wss://", "{{"],
        _ => &["http://", "https://", "{{"],
    };
    first.starts_with(method) && schemes.iter().any(|one| url.starts_with(one))
}

/// Several `.http` files in a folder share the environment files, so only the first file carries them.
fn takes_environments(name: &str, beside: &dyn Beside) -> bool {
    let is_request_file = |path: &&String| {
        let lower = path.to_ascii_lowercase();
        !path.contains('/') && (lower.ends_with(".http") || lower.ends_with(".rest"))
    };
    let files = beside.list();
    files
        .iter()
        .find(is_request_file)
        .is_none_or(|first| first == name)
}

fn requests(
    name: &str,
    bytes: &[u8],
    beside: &dyn Beside,
    bundle: &mut Bundle,
) -> Result<(), Unreadable> {
    let file = parse::parse(&decode(bytes));
    for line in &file.skipped {
        bundle.note(
            "",
            format!(
                "line `{line}` calls another request, which has no equivalent, so it was skipped"
            ),
        );
    }
    if file.blocks.is_empty() {
        return Err(Unreadable::new(
            "no request found. Each request starts with a line such as GET https://…",
        ));
    }
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    let collection_name = if stem.is_empty() { "Request" } else { stem };
    let mut names = Names::default();
    let titled: Vec<(String, Option<String>)> = file
        .blocks
        .iter()
        .map(|block| {
            let given = block
                .directives
                .iter()
                .find(|(key, _)| key == "name")
                .map(|(_, value)| value.clone())
                .filter(|value| !value.is_empty());
            let title = given
                .clone()
                .or_else(|| Some(block.title.clone()).filter(|title| !title.is_empty()));
            let title = title.unwrap_or_else(|| {
                let (_, url) = request::request_line(&block.request_line);
                let url = url.split('?').next().unwrap_or(url);
                url.chars().take(80).collect()
            });
            (title, given)
        })
        .collect();
    for (_, given) in &titled {
        if let Some(given) = given {
            names.requests.insert(given.clone(), id_of(name, given));
        }
    }
    let mut children = vec![];
    for (block, (title, given)) in file.blocks.iter().zip(&titled) {
        let at = foreign::place(collection_name, title);
        let method = block.request_line.split_whitespace().next();
        if method == Some("GRPC") {
            bundle.note(title, "gRPC requests cannot be imported yet");
            continue;
        }
        let doc = request::read(block, title, &at, beside, bundle);
        let mut tree = match method {
            Some("WEBSOCKET") => {
                if !doc.scripts.before_request.is_empty() || !doc.scripts.after_response.is_empty()
                {
                    bundle.note(
                        &at,
                        "WebSocket has no scripts, so the scripts were left out",
                    );
                }
                foreign::socket(doc, request::messages(block, &at, beside, bundle))
            }
            _ => foreign::request(doc),
        };
        if let Some(given) = given {
            tree.id = id_of(name, given);
        }
        convert(&mut tree, &mut names, block, bundle);
        children.push(tree);
    }
    let mut variables: Vec<VariableDoc> = vec![];
    for (name, value) in &file.variables {
        let mut value = value.clone();
        names.convert(&mut value);
        variables.retain(|known| &known.name != name);
        variables.push(foreign::variable(name, value));
    }
    for lost in std::mem::take(&mut names.lost) {
        bundle.note(
            "",
            format!("“{lost}” has no equivalent and was left as text; fix it by hand"),
        );
    }
    let public = beside.read(PUBLIC).ok();
    let private = beside.read(PRIVATE).ok();
    if takes_environments(name, beside) {
        environments(public.as_deref(), private.as_deref(), bundle)?;
    }
    for shared in shared_variables(public.as_deref(), private.as_deref()) {
        foreign::add_variable(&mut variables, shared);
    }
    outside_variables(
        &names.outside,
        beside,
        &mut variables,
        collection_name,
        bundle,
    );
    let doc = CollectionDoc {
        name: collection_name.to_owned(),
        variables,
        ..CollectionDoc::default()
    };
    let mut tree = foreign::collection(doc, children);
    foreign::hide_secrets(&mut tree, beside, bundle);
    bundle.collections.push(tree);
    Ok(())
}

/// Rewrite the variables of a request just read.
fn convert(tree: &mut Tree, names: &mut Names, block: &parse::Block, bundle: &mut Bundle) {
    let prompts: Vec<(&str, String)> = block
        .directives
        .iter()
        .filter(|(key, _)| key == "prompt")
        .map(|(_, value)| {
            let name = value.split_whitespace().next().unwrap_or_default();
            let secret = ["password", "passwd", "pass"];
            let mark = match secret.contains(&name.to_ascii_lowercase().as_str()) {
                true => "*",
                false => "",
            };
            (name, format!("{{{{?{mark}{name}}}}}"))
        })
        .filter(|(name, _)| !name.is_empty())
        .collect();
    let title = tree.doc.name().to_owned();
    let doc = Arc::make_mut(&mut tree.doc);
    names.setup = Some(vec![]);
    foreign::each_text(doc, &mut |text| {
        for (name, question) in &prompts {
            *text = text.replace(&format!("{{{{{name}}}}}"), question);
        }
        names.convert(text);
    });
    let lines = names.setup.take().unwrap_or_default();
    match doc {
        Doc::Request(doc) => foreign::prepend(lines, &mut doc.scripts.before_request),
        _ if !lines.is_empty() => bundle.note(
            &title,
            "WebSocket has no scripts, so the values made before sending are missing",
        ),
        _ => {}
    }
    for lost in std::mem::take(&mut names.lost) {
        bundle.note(
            &title,
            format!("“{lost}” has no equivalent and was left as text; fix it by hand"),
        );
    }
}

fn object(bytes: Option<&[u8]>) -> Result<serde_json::Map<String, Value>, Unreadable> {
    let Some(bytes) = bytes else {
        return Ok(serde_json::Map::new());
    };
    match foreign::json(bytes)? {
        Value::Object(map) => Ok(map),
        _ => Err(Unreadable::new(
            "an environment file must be an object whose keys are environment names",
        )),
    }
}

fn environments(
    public: Option<&[u8]>,
    private: Option<&[u8]>,
    bundle: &mut Bundle,
) -> Result<(), Unreadable> {
    let public = object(public)?;
    let private = object(private)?;
    let mut names: Vec<&String> = public.keys().chain(private.keys()).collect();
    let mut seen = std::collections::HashSet::new();
    names.retain(|name| *name != SHARED && seen.insert(*name));
    for name in names {
        let mut variables: Vec<VariableDoc> = vec![];
        for (source, is_private) in [(&private, true), (&public, false)] {
            let Some(Value::Object(map)) = source.get(name) else {
                continue;
            };
            for (key, value) in map {
                // The auth and SSL settings of HTTP Client are not variables.
                if value.is_object() || value.is_array() {
                    bundle.note(name, format!("{key} is not a variable, so it was skipped"));
                    continue;
                }
                let mut doc = foreign::variable(key, value.clone());
                doc.secret |= is_private;
                if let Some(Value::String(text)) = &mut doc.value {
                    Names::default().convert(text);
                }
                foreign::add_variable(&mut variables, doc);
            }
        }
        bundle.environments.push(EnvironmentDoc {
            name: name.clone(),
            variables,
            ..EnvironmentDoc::default()
        });
    }
    Ok(())
}

fn shared_variables(public: Option<&[u8]>, private: Option<&[u8]>) -> Vec<VariableDoc> {
    let mut found = vec![];
    for (bytes, is_private) in [(private, true), (public, false)] {
        let Ok(map) = object(bytes) else { continue };
        let Some(Value::Object(shared)) = map.get(SHARED) else {
            continue;
        };
        for (key, value) in shared {
            let mut doc = foreign::variable(key, value.clone());
            doc.secret |= is_private;
            foreign::add_variable(&mut found, doc);
        }
    }
    found
}

/// Operating system variables and `.env` variables become secret variables of the collection.
fn outside_variables(
    names: &[String],
    beside: &dyn Beside,
    variables: &mut Vec<VariableDoc>,
    place: &str,
    bundle: &mut Bundle,
) {
    if names.is_empty() {
        return;
    }
    let file = beside.dotenv().unwrap_or_default();
    let values = parse_dotenv(&decode(&file)).unwrap_or_default();
    let mut missing: Vec<&str> = vec![];
    for name in names {
        let found = values.iter().rev().find(|(known, _)| known == name);
        let value = found.map(|(_, value)| value.clone()).unwrap_or_default();
        let is_missing = value.is_empty();
        let doc = VariableDoc {
            secret: true,
            ..VariableDoc::new(name, value)
        };
        if foreign::add_variable(variables, doc) && is_missing {
            missing.push(name);
        }
    }
    if !missing.is_empty() {
        bundle.note(
            place,
            format!(
                "environment variable {} is not in the .env file; fill in its value in the \
                 collection variables",
                missing.join(", ")
            ),
        );
    }
}

#[cfg(test)]
mod tests;
