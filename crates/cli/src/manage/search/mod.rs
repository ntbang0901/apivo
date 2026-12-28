//! `s1post search`: finds requests, collections, folders, environments, datasets, mocks, specs and workspaces.

mod fields;
pub(super) mod specs;

use std::{collections::HashSet, path::Path};

use anyhow::Result;
use s1post_inspect::find::{Finder, Query};
use s1post_shared::search::places::{Place, parts_of};
use s1post_store::{Doc, Kind, Workspace};
use serde_json::{Value, json};

use self::fields::{FIELDS, kind_of, values};
use super::{
    filter::Filter,
    find, items,
    out::{Out, table},
    space::{self, Space},
};
use crate::{
    args::{SearchArgs, SearchKind},
    fail::Fail,
    problem::hide,
    vault,
};

/// Matches listed per result.
const SHOWN: usize = 3;
const WIDEST: usize = 120;

struct Hit {
    kind: SearchKind,
    json: Value,
    path: String,
    by_name: bool,
}

struct Wanted {
    finder: Option<Finder>,
    filter: Option<Filter>,
}

pub fn run(args: &SearchArgs, out: &Out) -> Result<u8> {
    let finder = match args.text.as_deref().filter(|text| !text.is_empty()) {
        Some(text) => {
            let query = Query {
                text: text.to_owned(),
                case: args.case,
                regex: args.regex,
                ..Query::default()
            };
            let finder = Finder::new(&query);
            Some(finder.map_err(|error| {
                Fail::usage(format!("invalid regular expression: {}", error.message))
            })?)
        }
        None => None,
    };
    let mut conditions = vec![];
    // The JSON form beats the text form, so a script building conditions need not care about what was typed.
    match (&args.filter_json, &args.filter) {
        (Some(json), _) => conditions.push(Filter::read_json(json, &FIELDS)?),
        (None, Some(text)) => conditions.push(Filter::read(text, &FIELDS)?),
        (None, None) => {}
    }
    for (field, value) in [("method", &args.method), ("tag", &args.tag)] {
        if let Some(value) = value {
            conditions.push(Filter::Is {
                field: field.to_owned(),
                test: super::filter::Test::Equals,
                values: vec![value.clone()],
                not: false,
            });
        }
    }
    let wanted = Wanted {
        finder,
        filter: (!conditions.is_empty()).then_some(Filter::All(conditions)),
    };
    let asked = |kind| args.kind.is_empty() || args.kind.contains(&kind);
    let mut hits = vec![];
    if asked(SearchKind::Workspace) && args.within.is_none() {
        workspaces(&wanted, &mut hits)?;
    }
    let only_workspaces = args.kind == [SearchKind::Workspace];
    if !only_workspaces {
        for space in spaces(args)? {
            let within = match &args.within {
                Some(place) => Some(items::id(
                    &space,
                    place,
                    &[Kind::Collection, Kind::Folder],
                    "collection hay folder",
                )?),
                None => None,
            };
            elements(&space.files, within.as_deref(), &wanted, &mut hits);
            if asked(SearchKind::Spec) && within.is_none() {
                specs::search(&space.files, &wanted, &mut hits);
            }
        }
    }
    hits.retain(|hit| asked(hit.kind));
    // Name matches come first.
    hits.sort_by(|one, two| (!one.by_name, &one.path).cmp(&(!two.by_name, &two.path)));
    report(args, out, hits)?;
    Ok(0)
}

fn spaces(args: &SearchArgs) -> Result<Vec<Space>> {
    if !args.all_workspaces {
        return Ok(vec![space::open(args.common.workspace.as_deref(), None)?]);
    }
    let rows = space::known(vault::open()?.as_ref())?;
    let listed = rows.into_iter().filter(|row| row.listed);
    let all = listed.filter_map(|row| Workspace::open(Path::new(&row.path)).ok());
    Ok(all.map(Space::of).collect())
}

impl Wanted {
    /// The matching pieces of text. `None` when nothing matches.
    fn matches(&self, pieces: &[(Place, String, bool)]) -> Option<Vec<Value>> {
        let Some(finder) = &self.finder else {
            return Some(vec![]);
        };
        let mut found = vec![];
        for (place, text, secret) in pieces {
            let first = finder
                .find(text)
                .ok()
                .and_then(|all| all.into_iter().next());
            let Some(first) = first else {
                continue;
            };
            let shown = (!secret).then(|| around(text, first.range.start));
            found.push(json!({"place": place, "text": shown}));
        }
        (!found.is_empty()).then_some(found)
    }

    fn passes(&self, values: &dyn Fn(&str) -> Vec<String>) -> bool {
        self.filter
            .as_ref()
            .is_none_or(|filter| filter.matches(values))
    }
}

/// The line holding the match, with anything that looks like a secret masked.
fn around(text: &str, at: usize) -> String {
    let start = text[..at].rfind('\n').map_or(0, |at| at + 1);
    let line = text[start..].lines().next().unwrap_or_default();
    let line = hide(line.trim());
    match line.char_indices().nth(WIDEST) {
        Some((end, _)) => format!("{}…", &line[..end]),
        None => line,
    }
}

fn pieces(doc: &Doc) -> Vec<(Place, String, bool)> {
    let mut all = vec![];
    parts_of(doc).visit(&mut |piece| {
        all.push((piece.place, piece.text.into_owned(), piece.secret));
    });
    all
}

fn elements(files: &Workspace, within: Option<&str>, wanted: &Wanted, hits: &mut Vec<Hit>) {
    for entry in files.entries() {
        let Some(kind) = kind_of(entry.kind) else {
            continue;
        };
        let inside = within.is_none_or(|within| {
            let line = files.lineage(&entry.id);
            line.iter().skip(1).any(|above| above.id == within)
        });
        if !inside || !wanted.passes(&|field| values(files, entry, field)) {
            continue;
        }
        let Some(matches) = wanted.matches(&pieces(&entry.doc)) else {
            continue;
        };
        let by_name = matches.iter().any(|one| one["place"] == "name");
        let mut json = find::view(files, entry);
        json["kind"] = json!(kind);
        json["workspace"] = json!(files.manifest().name);
        if let Doc::Request(doc) = entry.doc.as_ref() {
            json["method"] = json!(doc.method);
            json["url"] = json!(super::view::mask(false).url(&doc.url));
        }
        json["matches"] = json!(matches);
        hits.push(Hit {
            kind,
            path: find::address(files, &entry.id),
            json,
            by_name,
        });
    }
}

fn workspaces(wanted: &Wanted, hits: &mut Vec<Hit>) -> Result<()> {
    let known = space::known(vault::open()?.as_ref())?;
    for row in known.into_iter().filter(|row| row.listed) {
        let pieces = [
            (Place::Name, row.name.clone(), false),
            (Place::Address, row.path.clone(), false),
        ];
        let values = |field: &str| match field {
            "kind" => vec!["workspace".to_owned()],
            "name" => vec![row.name.clone()],
            "path" => vec![row.path.clone()],
            _ => vec![],
        };
        if !wanted.passes(&values) {
            continue;
        }
        let Some(matches) = wanted.matches(&pieces) else {
            continue;
        };
        hits.push(Hit {
            kind: SearchKind::Workspace,
            by_name: matches.iter().any(|one| one["place"] == "name"),
            path: row.name.clone(),
            json: json!({
                "kind": "workspace",
                "id": row.id,
                "name": row.name,
                "path": row.name,
                "file": row.path,
                "matches": matches,
            }),
        });
    }
    Ok(())
}

fn report(args: &SearchArgs, out: &Out, hits: Vec<Hit>) -> Result<()> {
    let total = hits.len();
    let shown: Vec<Value> = hits
        .into_iter()
        .skip(args.cursor)
        .take(args.limit)
        .map(|hit| hit.json)
        .collect();
    if total == 0 && !out.json {
        out.note("Nothing found");
        return Ok(());
    }
    let next = args.cursor.saturating_add(shown.len());
    let next = (next < total && !shown.is_empty()).then(|| next.to_string());
    let all = json!({"results": shown, "total": total, "nextCursor": next});
    out.emit(&all, || {
        let rows: Vec<Vec<String>> = shown
            .iter()
            .map(|hit| {
                let text = |key: &str| hit[key].as_str().unwrap_or_default().to_owned();
                // Examples often repeat the request's URL, so once is enough.
                let mut seen = HashSet::new();
                let matched = hit["matches"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|one| one["place"] != "name")
                    .filter_map(|one| one["text"].as_str())
                    .filter(|text| seen.insert(*text))
                    .take(SHOWN)
                    .collect::<Vec<_>>()
                    .join(" | ");
                let mut path = text("path");
                if args.all_workspaces && hit["kind"] != "workspace" {
                    path = format!("{}: {path}", text("workspace"));
                }
                vec![text("kind"), text("method"), path, matched]
            })
            .collect();
        table(&rows)
    })?;
    if let Some(next) = next.filter(|_| !out.json) {
        let left = total - args.cursor - shown.len();
        out.note(&format!(
            "{left} more, add --cursor {next} to see them, or raise --limit"
        ));
    }
    Ok(())
}
