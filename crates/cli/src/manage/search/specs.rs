//! Đặc tả API nằm trong thư mục workspace, thứ không phải là phần tử của nó.

use std::{fs, path::PathBuf};

use s1post_exchange::{Alone, Chosen, Source, Unreadable};
use s1post_shared::search::places::Place;
use s1post_store::Workspace;
use serde_json::json;

use super::{Hit, Wanted};
use crate::{args::SearchKind, manage::find};

/// File lớn hơn thế này không phải là tài liệu API viết tay.
const LARGEST_SPEC: u64 = 20 * 1024 * 1024;

/// File OpenAPI, Swagger, RAML hay WSDL nằm trong thư mục workspace.
pub(in crate::manage) struct SpecFile {
    pub path: PathBuf,
    pub title: String,
    pub format: &'static str,
    pub problem: Option<Unreadable>,
}

pub(in crate::manage) fn spec_files(files: &Workspace) -> Vec<SpecFile> {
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
            let first = bundle.as_ref().ok().and_then(|one| one.collections.first());
            let title = first.map(|tree| tree.doc.name().to_owned());
            found.push(SpecFile {
                path,
                title: title.unwrap_or(name),
                format: format.id(),
                problem: bundle.err(),
            });
        }
    }
    found.sort_by(|one, two| one.path.cmp(&two.path));
    found
}

pub(super) fn search(files: &Workspace, wanted: &Wanted, hits: &mut Vec<Hit>) {
    for SpecFile {
        path,
        title,
        format,
        ..
    } in spec_files(files)
    {
        let file = find::relative(files, &path);
        let text = fs::read_to_string(&path).unwrap_or_default();
        // Đặc tả không có ID, đường dẫn file là thứ chỉ đúng một nó.
        let values = |field: &str| match field {
            "kind" => vec!["spec".to_owned()],
            "name" => vec![title.clone()],
            "path" | "id" => vec![file.clone()],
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
