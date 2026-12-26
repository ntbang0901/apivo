//! Thunder Client: file xuất, thư mục `thunder-tests/` trong repo, và thư mục dữ liệu trong VS Code.

mod request;
mod tests_table;

use s1post_store::{CollectionDoc, EnvironmentDoc, FolderDoc, Tree, VariableDoc};
use serde_json::Value;

use crate::{
    Beside, Bundle, Chosen, Format, Source, Unreadable,
    foreign::{self, field_of, list_of},
    text::{decode, top_keys},
};

pub struct ThunderClient;

/// Danh sách collection của cả thư mục dữ liệu; request nằm ở file bên cạnh.
pub(crate) const COLLECTIONS: &str = "thunderCollection.json";
pub(crate) const REQUESTS: &str = "thunderclient.json";
pub(crate) const ENVIRONMENTS: &str = "thunderEnvironment.json";

impl Format for ThunderClient {
    fn id(&self) -> &'static str {
        "thunder-client"
    }

    fn name(&self) -> &'static str {
        "Thunder Client"
    }

    fn recognizes(&self, source: &Source) -> bool {
        if [COLLECTIONS, REQUESTS, ENVIRONMENTS].contains(&source.name) {
            return true;
        }
        let text = decode(source.bytes);
        let keys = top_keys(&text);
        let has = |key: &str| keys.contains(&key);
        (has("client") || has("clientName")) && source.head().contains("\"Thunder Client\"")
            || has("_id") && (has("colName") && has("folders") || has("data") && has("name"))
    }

    fn read(&self, source: &Source, _: &Chosen, beside: &dyn Beside) -> Result<Bundle, Unreadable> {
        let file = foreign::json(source.bytes)?;
        let mut bundle = Bundle::default();
        match source.name {
            COLLECTIONS => {
                let requests = beside
                    .read(REQUESTS)
                    .ok()
                    .map(|bytes| foreign::json(&bytes))
                    .transpose();
                let requests = requests.unwrap_or_else(|error| {
                    bundle.note(REQUESTS, format!("{error}, nên không có request nào"));
                    None
                });
                let requests = requests.as_ref().and_then(Value::as_array);
                for one in file.as_array().into_iter().flatten() {
                    let id = field_of(one, "_id");
                    let own: Vec<&Value> = requests
                        .into_iter()
                        .flatten()
                        .filter(|request| field_of(request, "colId") == id)
                        .collect();
                    collection(one, &own, &mut bundle);
                }
            }
            REQUESTS => {
                let requests: Vec<&Value> = file.as_array().into_iter().flatten().collect();
                let whole = serde_json::json!({ "colName": "Thunder Client" });
                collection(&whole, &requests, &mut bundle);
            }
            _ => match &file {
                Value::Array(list) => list.iter().for_each(|one| environment(one, &mut bundle)),
                one if is_environment(one) => environment(one, &mut bundle),
                one => {
                    let own: Vec<&Value> = list_of(one, "requests").iter().collect();
                    collection(one, &own, &mut bundle);
                }
            },
        }
        foreign::unique_notes(&mut bundle);
        Ok(bundle)
    }
}

fn is_environment(value: &Value) -> bool {
    value.get("environmentName").is_some() || value.get("data").is_some()
}

fn environment(value: &Value, bundle: &mut Bundle) {
    let mut name = field_of(value, "environmentName");
    if name.is_empty() {
        name = field_of(value, "name");
    }
    let rows = match value.get("data") {
        Some(_) => list_of(value, "data"),
        None => list_of(value, "variables"),
    };
    let mut encrypted = vec![];
    let variables: Vec<VariableDoc> = rows
        .iter()
        .filter_map(|row| {
            let name = field_of(row, "name");
            let mut text = field_of(row, "value");
            let is_encrypted = row["encrypted"] == Value::Bool(true);
            if is_encrypted {
                // Giá trị đã mã hóa bằng khóa của Thunder Client thì không đọc lại được.
                text.clear();
                encrypted.push(name.clone());
            }
            let mut doc = foreign::variable(&name, request::variables_in(&text));
            doc.secret |= is_encrypted;
            (!name.is_empty()).then_some(doc)
        })
        .collect();
    if !encrypted.is_empty() {
        bundle.note(
            &name,
            format!(
                "biến {} được Thunder Client mã hóa nên không đọc được, hãy nhập lại giá trị",
                encrypted.join(", ")
            ),
        );
    }
    let is_global = value["global"] == Value::Bool(true) || name == "Global Env";
    if is_global {
        bundle.globals.extend(variables);
    } else {
        bundle.environments.push(EnvironmentDoc {
            name,
            variables,
            ..EnvironmentDoc::default()
        });
    }
}

struct Collection<'a, 'b> {
    folders: &'a [Value],
    requests: &'a [&'a Value],
    bundle: &'b mut Bundle,
}

fn collection(value: &Value, requests: &[&Value], bundle: &mut Bundle) {
    let mut name = field_of(value, "collectionName");
    if name.is_empty() {
        name = field_of(value, "colName");
    }
    let settings = &value["settings"];
    let auth = request::auth(&settings["auth"], &name, bundle);
    let headers = request::rows(settings, "headers");
    let scripts = request::scripts(settings, &name, bundle);
    let mut build = Collection {
        folders: list_of(value, "folders"),
        requests,
        bundle,
    };
    let children = build.children("", "", 0);
    let doc = CollectionDoc {
        name,
        auth,
        headers,
        scripts,
        ..CollectionDoc::default()
    };
    let mut tree = foreign::collection(doc, children);
    foreign::each_doc(&mut tree, &mut |at, doc| {
        foreign::each_text(doc, &mut |text| {
            if text.contains("{{#") {
                *text = request::variables_in(text);
                if text.contains("{{#") {
                    bundle.note(
                        at,
                        "còn biến {{#…}} chưa có thứ tương ứng nên giữ nguyên chữ, hãy sửa tay",
                    );
                }
            }
        });
    });
    foreign::hide_secrets(&mut tree, bundle);
    bundle.collections.push(tree);
}

fn order(value: &Value) -> f64 {
    value["sortNum"].as_f64().unwrap_or(f64::MAX)
}

/// File hỏng có folder chứa chính nó thì cũng dừng được.
const DEEPEST: usize = 64;

impl Collection<'_, '_> {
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
            let doc = FolderDoc {
                auth: request::auth(&settings["auth"], &at, self.bundle),
                headers: request::rows(settings, "headers"),
                scripts: request::scripts(settings, &at, self.bundle),
                name,
                ..FolderDoc::default()
            };
            found.push(foreign::folder(doc, self.children(&id, &at, depth + 1)));
        }
        for raw in requests {
            let at = foreign::place(place, &field_of(raw, "name"));
            match request::read(raw, &at, self.bundle) {
                Some(doc) => found.push(foreign::request(doc)),
                None => self
                    .bundle
                    .note(&at, "request không có địa chỉ nên bị bỏ qua"),
            }
        }
        found
    }
}

#[cfg(test)]
mod tests;
