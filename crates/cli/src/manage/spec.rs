//! `apivo spec check`: tells a pipeline whether a collection still says what its specification says.
//! It compares as the app does and writes nothing.

use std::path::{self, Path};

use anyhow::{Context, Result};
use apivo_core::plural;
use apivo_http::{ClientConfig, ProxyConfig};
use apivo_shared::{
    import::{environment_variables, web::Downloader},
    spec::{Source, fresh, is_share, locate, read_collection, written},
};
use apivo_spec::drift::{self, Area, Change, ChangeKind, Choices, Comparison, Part, What};
use apivo_store::{CollectionSpec, Doc, Kind};
use serde_json::{Value, json};

use super::{find, out::Out, space};
use crate::{args::SpecCommand, fail::Fail, text::clean};

/// Returns 1 when the two differ.
pub async fn run(command: SpecCommand, chosen: Option<&str>, out: &Out) -> Result<u8> {
    let SpecCommand::Check { collection, spec } = command;
    let space = space::open(chosen, None)?;
    let entry = find::item(&space.files, &collection, &[Kind::Collection], "collection")?;
    let (current, _) = read_collection(&space.files, &entry.id)?;
    let record = match current.doc.as_ref() {
        Doc::Collection(doc) => CollectionSpec::of(&doc.extra).unwrap_or_default(),
        _ => CollectionSpec::default(),
    };
    let root = space.files.root();
    let source = match &spec {
        // A path typed here is meant from here, not from the workspace.
        Some(typed) if !typed.contains("://") => {
            let full = path::absolute(typed).with_context(|| typed.clone())?;
            locate(root, &full.to_string_lossy())?
        }
        Some(typed) => locate(root, typed)?,
        None => linked(root, &record.source)?,
    };
    let config = ClientConfig {
        proxy: ProxyConfig {
            from_environment: true,
            ..ProxyConfig::default()
        },
        ..ClientConfig::default()
    };
    let connect = || Ok(Downloader::new(config.clone(), true));
    let names = environment_variables(&space.files);
    let fresh = fresh(&connect, names, &source, record.options).await?;
    let found = drift::compare(&current, &fresh, &Choices::default());
    let matches = found.changes.is_empty() && !found.servers_changed;
    let shown = written(root, &source).0;
    let name = current.doc.name();
    out.emit(&report(name, &shown, &found, matches), || {
        text(name, &shown, &found, matches)
    })?;
    Ok(u8::from(!matches))
}

/// The source the collection names. A workspace may come from someone else, so a file outside it
/// is read only when the person running the command names it.
fn linked(root: &Path, source: &str) -> Result<Source> {
    if source.is_empty() {
        let message = "this collection is not linked to a specification; give one with --spec";
        return Err(Fail::usage(message).into());
    }
    let outside = || {
        Fail::refused(
            "the specification is outside the workspace; give it with --spec to let the command \
             read it",
        )
    };
    if is_share(source) {
        return Err(outside().into());
    }
    match locate(root, source)? {
        Source::File(_, false) => Err(outside().into()),
        found => Ok(found),
    }
}

fn kind(change: &Change) -> &'static str {
    match change.kind {
        ChangeKind::Update => "changed",
        ChangeKind::Decision => "decision",
        ChangeKind::New => "new",
        ChangeKind::Gone => "removed",
        ChangeKind::Match => "unmatched",
    }
}

fn area(area: Area) -> &'static str {
    match area {
        Area::Name => "name",
        Area::Description => "description",
        Area::Url => "address",
        Area::Auth => "authorization",
        Area::Param => "param",
        Area::PathParam => "path variable",
        Area::Header => "header",
        Area::Body => "body",
        Area::BodyKey => "body key",
        Area::SavedBodies => "saved bodies",
        Area::Example => "example",
    }
}

fn what(what: What) -> &'static str {
    match what {
        What::Added => "added",
        What::Removed => "removed",
        What::Changed => "changed",
        What::Required => "now required",
    }
}

fn described(part: &Part) -> String {
    let name = match part.name.is_empty() {
        true => String::new(),
        false => format!(" {}", part.name),
    };
    format!("{}{name} {}", area(part.area), what(part.what))
}

/// Names and places only: values may hold what should not reach a build log.
fn report(name: &str, source: &str, found: &Comparison, matches: bool) -> Value {
    let differences: Vec<Value> = found
        .changes
        .iter()
        .map(|change| {
            let parts: Vec<Value> = change
                .parts
                .iter()
                .map(|part| {
                    json!({ "area": area(part.area), "name": part.name, "what": what(part.what) })
                })
                .collect();
            json!({
                "kind": kind(change),
                "id": change.id,
                "name": change.name,
                "method": change.method,
                "operation": change.at,
                "parts": parts,
            })
        })
        .collect();
    json!({
        "match": matches,
        "collection": name,
        "specification": source,
        "differences": differences,
        "serversChanged": found.servers_changed,
        "unchanged": found.unchanged,
    })
}

fn text(name: &str, source: &str, found: &Comparison, matches: bool) -> String {
    if matches {
        return format!("\"{}\" matches {}", clean(name), clean(source));
    }
    let count = plural(found.changes.len(), "difference");
    let mut lines = vec![format!(
        "\"{}\" differs from {}: {count}",
        clean(name),
        clean(source)
    )];
    for change in &found.changes {
        let parts: Vec<String> = change.parts.iter().map(described).collect();
        let line = format!(
            "  {:9}  {:7} {}  {}",
            kind(change),
            change.method,
            change.name,
            parts.join(", ")
        );
        // A name from the specification must not start a line of its own in a build log.
        lines.push(clean(&line).replace('\n', " ").trim_end().to_owned());
    }
    if found.servers_changed {
        lines.push("  The server addresses changed".into());
    }
    lines.join("\n")
}
