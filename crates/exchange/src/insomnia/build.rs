//! Dựng collection, biến và môi trường từ danh sách phần tử kiểu v4.

use std::collections::{HashMap, HashSet};

use s1post_store::{CollectionDoc, EnvironmentDoc, FolderDoc, Scripts, Tree, VariableDoc, id_from};
use serde_json::{Map, Value};

use super::{auth, request, template};
use crate::{
    Bundle, ENVIRONMENT_ID,
    foreign::{self, field_of, flag_of, list_of},
    script::{Dialect, translate_scripts},
};

struct Source<'a> {
    /// Con của mỗi phần tử, đã xếp theo thứ tự trong app.
    children: HashMap<String, Vec<&'a Value>>,
    /// Tên của từng request, để viết `{{$response(…)}}`.
    names: HashMap<String, String>,
}

pub(super) fn build(resources: &[Value], bundle: &mut Bundle) {
    let mut source = Source {
        children: HashMap::new(),
        names: HashMap::new(),
    };
    for resource in resources {
        let parent = field_of(resource, "parentId");
        source.children.entry(parent).or_default().push(resource);
        if field_of(resource, "_type") == "request" {
            source
                .names
                .insert(field_of(resource, "_id"), field_of(resource, "name"));
        }
    }
    let order = |value: &&Value| value["metaSortKey"].as_f64().unwrap_or(0.0);
    for list in source.children.values_mut() {
        list.sort_by(|a, b| order(a).total_cmp(&order(b)));
    }
    let workspaces = resources
        .iter()
        .filter(|one| field_of(one, "_type") == "workspace");
    for workspace in workspaces {
        match field_of(workspace, "scope").as_str() {
            "environment" => global_environment(workspace, &source, bundle),
            "mock-server" => {
                bundle.note(field_of(workspace, "name"), "mock server không được nhập")
            }
            _ => collection(workspace, &source, bundle),
        }
    }
}

impl<'a> Source<'a> {
    fn of(&self, parent: &str, kind: &str) -> Vec<&'a Value> {
        let children = self.children.get(parent).map_or(&[][..], Vec::as_slice);
        children
            .iter()
            .copied()
            .filter(|one| field_of(one, "_type") == kind)
            .collect()
    }
}

fn collection(workspace: &Value, source: &Source, bundle: &mut Bundle) {
    let id = field_of(workspace, "_id");
    let name = field_of(workspace, "name");
    let mut variables = vec![];
    let mut environments = vec![];
    for base in source.of(&id, "environment") {
        for variable in environment_variables(base) {
            foreign::add_variable(&mut variables, variable);
        }
        for sub in source.of(&field_of(base, "_id"), "environment") {
            environments.push(environment(sub, &field_of(sub, "name")));
        }
    }
    left_behind(&id, &name, source, bundle);
    let mut scripts = Scripts {
        before_request: field_of(workspace, "preRequestScript"),
        after_response: field_of(workspace, "afterResponseScript"),
    };
    translate_scripts(&mut scripts, Dialect::Insomnia, &name, bundle);
    let auth = auth::read(&workspace["authentication"], &name, bundle);
    let headers = request::headers(workspace);
    let mut walk = Walk {
        source,
        bundle,
        variables,
        seen: HashSet::new(),
    };
    let children = walk.children(&id, "");
    let variables = walk.variables;
    let jar_cookies: usize = source
        .of(&id, "cookie_jar")
        .iter()
        .map(|jar| list_of(jar, "cookies").len())
        .sum();
    if jar_cookies > 0 {
        bundle.note(
            &name,
            format!("{jar_cookies} cookie trong cookie jar không được nhập, hãy đăng nhập lại"),
        );
    }
    let doc = CollectionDoc {
        name,
        description: field_of(workspace, "description"),
        headers,
        auth,
        scripts,
        variables,
        environments: environments
            .iter()
            .filter_map(|one: &EnvironmentDoc| one.extra.get(ENVIRONMENT_ID))
            .filter_map(|id| id.as_str().map(str::to_owned))
            .collect(),
        ..CollectionDoc::default()
    };
    let mut tree = foreign::collection(doc, children);
    tree.id = id_from(&id);
    template::convert(&mut tree, &source.names, bundle);
    for one in &mut environments {
        template::environment(one, bundle);
    }
    bundle.environments.extend(environments);
    foreign::hide_secrets(&mut tree, bundle);
    bundle.collections.push(tree);
}

/// Những thứ của workspace mà s1post không có chỗ đặt: nói ra, không bỏ lặng.
fn left_behind(id: &str, name: &str, source: &Source, bundle: &mut Bundle) {
    let has_spec = source
        .of(id, "api_spec")
        .iter()
        .any(|spec| !matches!(&spec["contents"], Value::Null) && spec["contents"] != "");
    if has_spec {
        bundle.note(
            name,
            "đặc tả API của design document không được nhập, hãy xuất nó ra file rồi nhập riêng",
        );
    }
    // Test nằm trong suite, còn file v5 thì treo thẳng vào workspace.
    let tests: usize = source
        .of(id, "unit_test_suite")
        .iter()
        .map(|suite| source.of(&field_of(suite, "_id"), "unit_test").len())
        .sum::<usize>()
        + source.of(id, "unit_test").len();
    if tests > 0 {
        bundle.note(
            name,
            format!("{tests} bài test của Insomnia không được nhập, hãy viết lại trong script"),
        );
    }
}

/// Môi trường dùng chung của cả project: bản gốc và các bản con đều thành môi trường.
fn global_environment(workspace: &Value, source: &Source, bundle: &mut Bundle) {
    let name = field_of(workspace, "name");
    for base in source.of(&field_of(workspace, "_id"), "environment") {
        let mut found = vec![environment(base, &name)];
        for sub in source.of(&field_of(base, "_id"), "environment") {
            found.push(environment(sub, &field_of(sub, "name")));
        }
        found.retain(|one| !one.variables.is_empty());
        for mut one in found {
            template::environment(&mut one, bundle);
            bundle.environments.push(one);
        }
    }
}

fn environment(value: &Value, name: &str) -> EnvironmentDoc {
    let mut doc = EnvironmentDoc {
        name: name.to_owned(),
        color: field_of(value, "color"),
        variables: environment_variables(value),
        ..EnvironmentDoc::default()
    };
    let id = id_from(&field_of(value, "_id"));
    doc.extra.insert(ENVIRONMENT_ID.into(), id.into());
    doc
}

fn environment_variables(environment: &Value) -> Vec<VariableDoc> {
    let mut confidential: HashSet<String> = list_of(environment, "confidentialKeys")
        .iter()
        .filter_map(|one| one.as_str().map(str::to_owned))
        .collect();
    let pairs = list_of(environment, "kvPairData");
    confidential.extend(
        pairs
            .iter()
            .filter(|pair| {
                flag_of(pair, "isConfidential") == Some(true) || field_of(pair, "type") == "secret"
            })
            .map(|pair| field_of(pair, "name")),
    );
    let mut found = vec![];
    if let Some(data) = environment["data"].as_object() {
        flatten("", data, &mut found);
    }
    for variable in &mut found {
        let root = variable.name.split('.').next().unwrap_or_default();
        variable.secret |= confidential.contains(&variable.name) || confidential.contains(root);
    }
    found
}

/// `{"api": {"host": …}}` thành biến `api.host`, đúng như cách viết `{{ _.api.host }}` trỏ tới nó.
fn flatten(prefix: &str, data: &Map<String, Value>, found: &mut Vec<VariableDoc>) {
    for (key, value) in data {
        // Kho bí mật của Insomnia được mã hóa bằng khóa của họ nên không đọc được.
        if prefix.is_empty() && key == "__insomnia_vault" {
            continue;
        }
        let name = match prefix {
            "" => key.clone(),
            _ => format!("{prefix}.{key}"),
        };
        match value {
            Value::Object(inner) if !inner.is_empty() => flatten(&name, inner, found),
            value => found.push(foreign::variable(&name, value.clone())),
        }
    }
}

struct Walk<'a, 'b> {
    source: &'a Source<'a>,
    bundle: &'b mut Bundle,
    /// Biến của collection: folder của s1post không có biến riêng.
    variables: Vec<VariableDoc>,
    /// Chặn file hỏng có phần tử là cha của chính nó.
    seen: HashSet<String>,
}

impl Walk<'_, '_> {
    fn children(&mut self, parent: &str, place: &str) -> Vec<Tree> {
        let mut found = vec![];
        let children = self
            .source
            .children
            .get(parent)
            .cloned()
            .unwrap_or_default();
        for child in children {
            let id = field_of(child, "_id");
            let name = field_of(child, "name");
            let at = foreign::place(place, &name);
            match field_of(child, "_type").as_str() {
                "request_group" if self.seen.insert(id.clone()) => {
                    found.push(self.folder(child, &id, &name, &at));
                }
                "request" => {
                    let mut tree = foreign::request(request::read(child, &at, self.bundle));
                    tree.id = id_from(&id);
                    found.push(tree);
                }
                "grpc_request" => self.bundle.note(at, "request gRPC chưa nhập được"),
                "websocket_request" | "socket_io_request" => {
                    self.bundle.note(at, "request WebSocket chưa nhập được");
                }
                _ => {}
            }
        }
        found
    }

    fn folder(&mut self, group: &Value, id: &str, name: &str, at: &str) -> Tree {
        if let Some(data) = group["environment"].as_object() {
            let mut own = vec![];
            flatten("", data, &mut own);
            for variable in own {
                let name = variable.name.clone();
                if !foreign::add_variable(&mut self.variables, variable) {
                    self.bundle.note(
                        at,
                        format!(
                            "biến {name} của folder trùng tên biến của collection nên giá trị của \
                             folder bị bỏ"
                        ),
                    );
                } else {
                    self.bundle.note(
                        at,
                        format!("biến {name} của folder được chuyển lên collection"),
                    );
                }
            }
        }
        let mut scripts = Scripts {
            before_request: field_of(group, "preRequestScript"),
            after_response: field_of(group, "afterResponseScript"),
        };
        translate_scripts(&mut scripts, Dialect::Insomnia, at, self.bundle);
        let doc = FolderDoc {
            name: name.to_owned(),
            description: field_of(group, "description"),
            headers: request::headers(group),
            auth: auth::read(&group["authentication"], at, self.bundle),
            scripts,
            ..FolderDoc::default()
        };
        let mut tree = foreign::folder(doc, self.children(id, at));
        tree.id = id_from(id);
        tree
    }
}
