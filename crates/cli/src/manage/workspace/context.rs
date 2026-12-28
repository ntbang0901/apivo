//! Overview of a workspace in one command, for people new to the project and for coding agents.

use anyhow::Result;
use s1post_core::plural;
use s1post_runner::Redactor;
use s1post_store::{Doc, Tree};
use serde_json::{Map, Value, json};
use time::UtcOffset;

use super::{activity, counts};
use crate::{
    args::Section,
    manage::{find, items, out::Out, search::specs, space::Space},
};

/// Bump when a key changes meaning or goes away.
const SCHEMA: u32 = 1;

pub fn run(
    space: &Space,
    wanted: &[Section],
    limit: usize,
    out: &Out,
    offset: UtcOffset,
) -> Result<()> {
    let files = &space.files;
    let shows = |section| wanted.is_empty() || wanted.contains(&section);
    let mask = Redactor::new();
    let mut sections = Map::new();
    let mut text = vec![format!("Workspace \"{}\"", files.manifest().name)];
    let mut partial = false;
    let mut section = |key: &str, title: &str, mut rows: Vec<(Value, String)>| {
        let total = rows.len();
        partial |= total > limit;
        rows.truncate(limit);
        text.push(format!("\n{title} ({total})"));
        let (values, lines): (Vec<Value>, Vec<String>) = rows.into_iter().unzip();
        text.extend(lines.iter().map(|line| format!("  {line}")));
        if total > limit {
            text.push(format!(
                "  … {} more, raise --limit to see them",
                total - limit
            ));
        }
        sections.insert(key.to_owned(), Value::from(values));
    };

    let mut trees = vec![];
    for id in files.collections() {
        trees.push(files.tree(id)?);
    }
    if shows(Section::Collections) {
        let rows = trees.iter().map(|tree| {
            let name = tree.doc.name();
            let count = requests(tree).len();
            let description = match tree.doc.as_ref() {
                Doc::Collection(doc) => doc.description.clone(),
                _ => String::new(),
            };
            let value = json!({
                "name": name,
                "description": mask.text(&description),
                "requests": count,
            });
            (value, format!("{name}: {}", plural(count, "request")))
        });
        section("collections", "Collection", rows.collect());
    }
    if shows(Section::Requests) {
        let all = trees.iter().flat_map(requests);
        let rows = all.map(|tree| {
            let path = find::address(files, &tree.id);
            let doc = tree.doc.as_ref();
            let method = items::method(doc).unwrap_or_default();
            let url = doc.common().map_or("", |common| common.url);
            let url = mask.url(url);
            let value = json!({"path": path, "method": method, "url": url});
            (value, format!("{method} {path}  {url}"))
        });
        section("requests", "Request", rows.collect());
    }
    if shows(Section::Environments) {
        let rows = files.environments().iter().filter_map(|id| {
            let Ok(Doc::Environment(doc)) = files.get(id).map(|entry| entry.doc.as_ref()) else {
                return None;
            };
            let variables: Vec<Value> = doc
                .variables
                .iter()
                .map(|one| json!({"name": one.name, "secret": one.secret}))
                .collect();
            let names: Vec<&str> = doc.variables.iter().map(|one| one.name.as_str()).collect();
            let value = json!({"name": doc.name, "careful": doc.careful, "variables": variables});
            Some((value, format!("{}: {}", doc.name, names.join(", "))))
        });
        section("environments", "Environment", rows.collect());
    }
    if shows(Section::Datasets) {
        let rows = files.datasets().iter().filter_map(|id| {
            let Ok(Doc::Dataset(doc)) = files.get(id).map(|entry| entry.doc.as_ref()) else {
                return None;
            };
            let sources: Vec<&str> = doc.sources.iter().map(|one| one.name.as_str()).collect();
            let views: Vec<&str> = doc.views.iter().map(|one| one.name.as_str()).collect();
            let line = format!("{}: {}", doc.name, sources.join(", "));
            let value = json!({"name": doc.name, "sources": sources, "views": views});
            Some((value, line))
        });
        section("datasets", "Dataset", rows.collect());
    }
    if shows(Section::Mocks) {
        let rows = files.mocks().iter().filter_map(|id| {
            let Ok(Doc::Mock(doc)) = files.get(id).map(|entry| entry.doc.as_ref()) else {
                return None;
            };
            let name_of = |id: &Option<String>| {
                let entry = files.get(id.as_deref()?).ok()?;
                Some(entry.doc.name().to_owned())
            };
            let collection = name_of(&doc.collection);
            let environment = name_of(&doc.environment);
            let line = format!(
                "{} (port {}), examples from {}",
                doc.name,
                doc.port,
                collection.as_deref().unwrap_or("no collection")
            );
            let value = json!({
                "name": doc.name,
                "port": doc.port,
                "collection": collection,
                "environment": environment,
            });
            Some((value, line))
        });
        section("mocks", "Mock", rows.collect());
    }
    if shows(Section::Specs) {
        let rows = specs::spec_files(files).into_iter().map(|spec| {
            let name = spec.title;
            let file = find::relative(files, &spec.path);
            let line = format!("{name}: {file}");
            (
                json!({"name": name, "file": file, "format": spec.format}),
                line,
            )
        });
        section("specs", "API descriptions", rows.collect());
    }
    if shows(Section::Activity) {
        // Ask for one extra entry to know whether there are more.
        let changes = activity::recent(space, limit.saturating_add(1))?;
        let rows = changes.iter().map(|change| {
            let mut line = change.row(offset);
            line.retain(|cell| !cell.is_empty());
            (change.view(), line.join("  "))
        });
        section("activity", "Recent changes", rows.collect());
    }
    let manifest = files.manifest();
    let json = json!({
        "schemaVersion": SCHEMA,
        "workspace": {
            "name": manifest.name,
            "description": manifest.description,
            "path": files.root().display().to_string(),
        },
        "counts": counts(files),
        "sections": sections,
        "partial": partial,
    });
    out.emit(&json, || text.join("\n"))
}

/// Requests and other sendable items, in tree order.
fn requests(tree: &Tree) -> Vec<&Tree> {
    if tree.doc.kind().is_item() {
        return vec![tree];
    }
    tree.children.iter().flat_map(requests).collect()
}
