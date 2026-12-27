//! `s1post search`: tìm request, collection, folder, environment, spec và workspace.

use std::{fs, path::Path};

use anyhow::Result;
use s1post_exchange::{Alone, Chosen, Source};
use s1post_inspect::find::{Finder, Query};
use s1post_shared::search::places::{Place, parts_of};
use s1post_store::{Doc, Entry, Kind, Workspace};
use serde_json::{Value, json};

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

const FIELDS: [&str; 9] = [
    "kind",
    "name",
    "method",
    "url",
    "tag",
    "auth",
    "collection",
    "path",
    "variable",
];
/// Số chỗ khớp được kể cho mỗi kết quả.
const SHOWN: usize = 3;
const WIDEST: usize = 120;
/// File lớn hơn thế này không phải là tài liệu API viết tay.
const LARGEST_SPEC: u64 = 20 * 1024 * 1024;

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
                Fail::usage(format!("biểu thức chính quy sai: {}", error.message))
            })?)
        }
        None => None,
    };
    let mut conditions = vec![];
    if let Some(text) = &args.filter {
        conditions.push(Filter::read(text, &FIELDS)?);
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
                specs(&space.files, &wanted, &mut hits);
            }
        }
    }
    hits.retain(|hit| asked(hit.kind));
    // Khớp ở tên đứng trước.
    hits.sort_by(|one, two| (!one.by_name, &one.path).cmp(&(!two.by_name, &two.path)));
    report(args, out, hits)?;
    Ok(0)
}

fn spaces(args: &SearchArgs) -> Result<Vec<Space>> {
    if !args.all_workspaces {
        return Ok(vec![space::open(args.common.workspace.as_deref(), None)?]);
    }
    let rows = match vault::open()? {
        Some(db) => db.workspaces()?,
        None => vec![],
    };
    let listed = rows.into_iter().filter(|row| row.listed);
    let all = listed.filter_map(|row| Workspace::open(Path::new(&row.path)).ok());
    Ok(all.map(Space::of).collect())
}

impl Wanted {
    /// Những đoạn chữ khớp. `None` khi không khớp.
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

/// Dòng chứa chỗ khớp, đã che những gì trông như bí mật.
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

fn kind_of(kind: Kind) -> Option<SearchKind> {
    match kind {
        Kind::Request | Kind::WebSocket => Some(SearchKind::Request),
        Kind::Collection => Some(SearchKind::Collection),
        Kind::Folder => Some(SearchKind::Folder),
        Kind::Environment => Some(SearchKind::Environment),
        Kind::Mock => Some(SearchKind::Mock),
        Kind::Dataset => None,
    }
}

fn values(files: &Workspace, entry: &Entry, field: &str) -> Vec<String> {
    let doc = entry.doc.as_ref();
    let trail = find::trail(files, &entry.id);
    match (field, doc) {
        ("kind", _) => kind_of(entry.kind)
            .and_then(|kind| serde_json::to_value(kind).ok())
            .and_then(|kind| kind.as_str().map(str::to_owned))
            .into_iter()
            .collect(),
        ("name", _) => vec![doc.name().to_owned()],
        ("path", _) => vec![trail.join("/")],
        ("collection", _) => match entry.kind {
            Kind::Environment | Kind::Mock => vec![],
            _ => trail.into_iter().take(1).collect(),
        },
        ("method", Doc::Request(doc)) => vec![doc.method.clone()],
        ("url", Doc::Request(doc)) => vec![doc.url.clone()],
        ("url", Doc::WebSocket(doc)) => vec![doc.url.clone()],
        ("tag", Doc::Request(doc)) => doc.tags.clone(),
        ("tag", Doc::Folder(doc)) => doc.tags.clone(),
        ("tag", Doc::Collection(doc)) => doc.tags.clone(),
        ("auth", Doc::Request(doc)) => doc.auth.iter().map(|auth| auth.kind.clone()).collect(),
        ("auth", Doc::Folder(doc)) => doc.auth.iter().map(|auth| auth.kind.clone()).collect(),
        ("auth", Doc::Collection(doc)) => doc.auth.iter().map(|auth| auth.kind.clone()).collect(),
        ("variable", Doc::Environment(doc)) => {
            doc.variables.iter().map(|one| one.name.clone()).collect()
        }
        ("variable", Doc::Collection(doc)) => {
            doc.variables.iter().map(|one| one.name.clone()).collect()
        }
        _ => vec![],
    }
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
    let Some(db) = vault::open()? else {
        return Ok(());
    };
    for row in db.workspaces()?.into_iter().filter(|row| row.listed) {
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

/// File OpenAPI, Swagger, RAML hay WSDL nằm trong thư mục workspace.
pub fn spec_files(files: &Workspace) -> Vec<(std::path::PathBuf, String, &'static str)> {
    let mut found = vec![];
    let mut waiting = vec![files.root().to_owned()];
    let own = [
        files.root().join("collections"),
        files.root().join("environments"),
    ];
    while let Some(folder) = waiting.pop() {
        let Ok(entries) = fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if name.starts_with('.') || ["node_modules", "target", "mocks"].contains(&name.as_str())
            {
                continue;
            }
            if kind.is_dir() {
                if !own.contains(&path) {
                    waiting.push(path);
                }
                continue;
            }
            let extension = path
                .extension()
                .and_then(|end| end.to_str())
                .unwrap_or_default();
            if !["yaml", "yml", "json", "raml", "wsdl", "wadl"].contains(&extension) {
                continue;
            }
            if entry.metadata().is_ok_and(|data| data.len() > LARGEST_SPEC) {
                continue;
            }
            let Ok(bytes) = fs::read(&path) else {
                continue;
            };
            let source = Source {
                name: &name,
                bytes: &bytes,
            };
            let format = s1post_spec::formats()
                .iter()
                .find(|format| format.recognizes(&source));
            let Some(format) = format else {
                continue;
            };
            let chosen = serde_json::Map::new();
            let bundle = format.read(&source, &Chosen::new(format.options(), &chosen), &Alone);
            let title = bundle.ok().and_then(|bundle| {
                let first = bundle.collections.first()?;
                Some(first.doc.name().to_owned())
            });
            found.push((path, title.unwrap_or(name), format.id()));
        }
    }
    found.sort();
    found
}

fn specs(files: &Workspace, wanted: &Wanted, hits: &mut Vec<Hit>) {
    for (path, title, format) in spec_files(files) {
        let file = find::relative(files, &path);
        let text = fs::read_to_string(&path).unwrap_or_default();
        let values = |field: &str| match field {
            "kind" => vec!["spec".to_owned()],
            "name" => vec![title.clone()],
            "path" => vec![file.clone()],
            _ => vec![],
        };
        if !wanted.passes(&values) {
            continue;
        }
        let pieces = [
            (Place::Name, title.clone(), false),
            (Place::Address, file.clone(), false),
            (Place::Body, text, false),
        ];
        let Some(matches) = wanted.matches(&pieces) else {
            continue;
        };
        hits.push(Hit {
            kind: SearchKind::Spec,
            by_name: matches.iter().any(|one| one["place"] == "name"),
            path: file.clone(),
            json: json!({
                "kind": "spec",
                "name": title,
                "format": format,
                "path": file,
                "file": file,
                "workspace": files.manifest().name,
                "matches": matches,
            }),
        });
    }
}

fn report(args: &SearchArgs, out: &Out, hits: Vec<Hit>) -> Result<()> {
    let total = hits.len();
    let shown: Vec<Value> = hits
        .into_iter()
        .take(args.limit)
        .map(|hit| hit.json)
        .collect();
    if total == 0 && !out.json {
        out.note("Không tìm thấy gì");
        return Ok(());
    }
    let all = json!({"results": shown, "total": total});
    out.emit(&all, || {
        let rows: Vec<Vec<String>> = shown
            .iter()
            .map(|hit| {
                let text = |key: &str| hit[key].as_str().unwrap_or_default().to_owned();
                let matched = hit["matches"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|one| one["place"] != "name")
                    .take(SHOWN)
                    .filter_map(|one| one["text"].as_str())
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
    if total > args.limit && !out.json {
        out.note(&format!(
            "Còn {} kết quả nữa, thêm --limit để xem",
            total - args.limit
        ));
    }
    Ok(())
}
