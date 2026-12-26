use std::collections::HashSet;

use s1post_store::{CollectionDoc, Doc, FolderDoc, Tree, new_id};
use serde_json::{Value, json};

use super::{chain::Ids, request, system, tests_table};
use crate::{
    Bundle,
    foreign::{self, field_of, list_of},
};

/// File hỏng có folder chứa chính nó thì cũng dừng được.
const DEEPEST: usize = 64;

/// Thư mục dữ liệu: danh sách collection và danh sách request riêng.
pub(super) fn of_folder(collections: &[&Value], requests: &[Value], bundle: &mut Bundle) {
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
        collection(one, &own, bundle);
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
                "{} request không thuộc collection nào trong danh sách nên được gom vào đây",
                lost.len()
            ),
        );
    }
    collection(&json!({ "colName": "Thunder Client" }), &lost, bundle);
}

pub(super) fn collection(value: &Value, requests: &[&Value], bundle: &mut Bundle) {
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
    foreign::hide_secrets(&mut tree, bundle);
    bundle.collections.push(tree);
}

/// Đổi biến hệ thống và những ID cũ mà script gọi bằng `runRequest`.
fn finish(tree: &mut Tree, ids: &Ids, bundle: &mut Bundle) {
    foreign::each_doc(tree, &mut |at, doc| {
        foreign::each_text(doc, &mut |text| {
            if text.contains("{{#") {
                *text = system::variables_in(text);
                if text.contains("{{#") {
                    bundle.note(
                        at,
                        "còn biến {{#…}} chưa có thứ tương ứng nên giữ nguyên chữ, hãy sửa tay",
                    );
                }
            }
        });
        let scripts = match doc {
            Doc::Collection(doc) => &mut doc.scripts,
            Doc::Folder(doc) => &mut doc.scripts,
            Doc::Request(doc) => &mut doc.scripts,
            Doc::Environment(_) => return,
        };
        for script in [&mut scripts.before_request, &mut scripts.after_response] {
            if !script.contains("runRequest(") {
                continue;
            }
            for (old, new) in ids {
                for quote in ['\'', '"'] {
                    let from = format!("runRequest({quote}{old}{quote}");
                    *script = script.replace(&from, &format!("runRequest({quote}{new}{quote}"));
                }
            }
        }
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
        // Phần tử mà folder chứa nó đã mất thì đưa ra ngoài cùng thay vì bỏ.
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
                self.bundle
                    .note(&at, "request không có địa chỉ nên bị bỏ qua");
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
