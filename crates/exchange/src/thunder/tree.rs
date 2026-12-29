use std::collections::HashSet;

use s1post_store::{CollectionDoc, FolderDoc, Tree, new_id};
use serde_json::{Value, json};

use super::{chain::Ids, request, system, tests_table};
use crate::{
    Beside, Bundle,
    foreign::{self, field_of, list_of},
};

/// Stops even on a broken file where a folder contains itself.
const DEEPEST: usize = 64;

/// The data folder: a collection list and a separate request list.
pub(super) fn of_folder(
    collections: &[&Value],
    requests: &[Value],
    beside: &dyn Beside,
    bundle: &mut Bundle,
) {
    let mut placed = HashSet::new();
    for one in collections {
        let id = field_of(one, "_id");
        let own: Vec<&Value> = requests
            .iter()
            .enumerate()
            .filter(|(_, request)| field_of(request, "colId") == id)
            .map(|(index, request)| {
                placed.insert(index);
                request
            })
            .collect();
        collection(one, &own, beside, bundle);
    }
    let lost: Vec<&Value> = requests
        .iter()
        .enumerate()
        .filter(|(index, _)| !placed.contains(index))
        .map(|(_, request)| request)
        .collect();
    if lost.is_empty() {
        return;
    }
    if !collections.is_empty() {
        bundle.note(
            "Thunder Client",
            format!(
                "requests in no listed collection were gathered here: {}",
                lost.len()
            ),
        );
    }
    let gathered = json!({ "colName": "Thunder Client" });
    collection(&gathered, &lost, beside, bundle);
}

pub(super) fn collection(
    value: &Value,
    requests: &[&Value],
    beside: &dyn Beside,
    bundle: &mut Bundle,
) {
    let mut name = field_of(value, "collectionName");
    if name.is_empty() {
        name = field_of(value, "colName");
    }
    let settings = &value["settings"];
    let ids: Ids = requests
        .iter()
        .map(|one| field_of(one, "_id"))
        .filter(|id| !id.is_empty())
        .map(|id| (id, new_id()))
        .collect();
    let auth = request::auth(&settings["auth"], &name, bundle);
    let headers = request::rows(settings, "headers");
    let mut scripts = request::scripts(settings, &ids, true, &name, bundle);
    tests_table::add(list_of(settings, "tests"), &name, &mut scripts, bundle);
    let mut build = Build {
        folders: list_of(value, "folders"),
        requests,
        base: field_of(&settings["options"], "baseUrl"),
        ids,
        bundle,
    };
    let children = build.children("", "", 0);
    let ids = build.ids;
    let doc = CollectionDoc {
        name,
        auth,
        headers,
        scripts,
        ..CollectionDoc::default()
    };
    let mut tree = foreign::collection(doc, children);
    finish(&mut tree, &ids, bundle);
    foreign::hide_secrets(&mut tree, beside, bundle);
    bundle.collections.push(tree);
}

/// Rewrite system variables and the old IDs that scripts pass to `runRequest`.
fn finish(tree: &mut Tree, ids: &Ids, bundle: &mut Bundle) {
    foreign::each_doc(tree, &mut |at, doc| {
        foreign::each_text(doc, &mut |text| {
            if text.contains("{{#") {
                *text = system::variables_in(text);
                if text.contains("{{#") {
                    let block = "{{#…}}";
                    bundle.note(
                        at,
                        format!(
                            "some {block} variables have no equivalent and were left as text; fix \
                             them by hand"
                        ),
                    );
                }
            }
        });
        foreign::each_script(doc, &mut |script| {
            if !script.contains("runRequest(") {
                return;
            }
            for (old, new) in ids {
                for quote in ['\'', '"'] {
                    let from = format!("runRequest({quote}{old}{quote}");
                    *script = script.replace(&from, &format!("runRequest({quote}{new}{quote}"));
                }
            }
        });
    });
}

fn order(value: &Value) -> f64 {
    value["sortNum"].as_f64().unwrap_or(f64::MAX)
}

struct Build<'a, 'b> {
    folders: &'a [Value],
    requests: &'a [&'a Value],
    base: String,
    ids: Ids,
    bundle: &'b mut Bundle,
}

impl Build<'_, '_> {
    fn children(&mut self, container: &str, place: &str, depth: usize) -> Vec<Tree> {
        let is_known = |id: &str| self.folders.iter().any(|one| field_of(one, "_id") == id);
        // Items whose folder is gone move to the top level rather than being dropped.
        let is_here = |one: &Value| {
            let parent = field_of(one, "containerId");
            parent == container || container.is_empty() && !is_known(&parent)
        };
        let mut folders: Vec<&Value> = self.folders.iter().filter(|one| is_here(one)).collect();
        folders.sort_by(|a, b| order(a).total_cmp(&order(b)));
        let mut requests: Vec<&Value> = self
            .requests
            .iter()
            .copied()
            .filter(|one| is_here(one))
            .collect();
        requests.sort_by(|a, b| order(a).total_cmp(&order(b)));
        let mut found = vec![];
        for folder in folders {
            let id = field_of(folder, "_id");
            if id.is_empty() || depth >= DEEPEST {
                continue;
            }
            let name = field_of(folder, "name");
            let at = foreign::place(place, &name);
            let settings = &folder["settings"];
            let mut scripts = request::scripts(settings, &self.ids, true, &at, self.bundle);
            tests_table::add(list_of(settings, "tests"), &at, &mut scripts, self.bundle);
            let doc = FolderDoc {
                auth: request::auth(&settings["auth"], &at, self.bundle),
                headers: request::rows(settings, "headers"),
                scripts,
                name,
                ..FolderDoc::default()
            };
            found.push(foreign::folder(doc, self.children(&id, &at, depth + 1)));
        }
        for raw in requests {
            let at = foreign::place(place, &field_of(raw, "name"));
            let Some(doc) = request::read(raw, &self.base, &self.ids, &at, self.bundle) else {
                self.bundle.note(&at, "a request without a URL was skipped");
                continue;
            };
            let mut tree = foreign::request(doc);
            if let Some(id) = self.ids.get(&field_of(raw, "_id")) {
                tree.id.clone_from(id);
            }
            found.push(tree);
        }
        found
    }
}
