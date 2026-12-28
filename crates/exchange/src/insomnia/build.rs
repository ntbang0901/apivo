//! Dựng collection, biến và môi trường từ danh sách phần tử kiểu v4.

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    sync::Arc,
};

use s1post_store::{
    CollectionDoc, Doc, EnvironmentDoc, FolderDoc, Scripts, Tree, VariableDoc, id_from,
};
use serde_json::{Map, Value};

use super::{auth, request, template};
use crate::{
    Beside, Bundle, ENVIRONMENT_ID,
    foreign::{self, Sample, field_of, flag_of, list_of},
    script::{Dialect, translate_scripts},
};

struct Source<'a> {
    /// Con của mỗi phần tử, đã xếp theo thứ tự trong app.
    children: HashMap<String, Vec<&'a Value>>,
    /// Tên của từng request, để viết `{{$response(…)}}`.
    names: HashMap<String, String>,
}

pub(super) fn build(resources: &[Value], beside: &dyn Beside, bundle: &mut Bundle) {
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
            _ => collection(workspace, &source, beside, bundle),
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

fn collection(workspace: &Value, source: &Source, beside: &dyn Beside, bundle: &mut Bundle) {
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
        elsewhere: environments
            .iter()
            .flat_map(|one: &EnvironmentDoc| &one.variables)
            .map(|one| one.name.clone())
            .collect(),
        overridden: BTreeSet::new(),
        seen: HashSet::new(),
    };
    let children = walk.children(&id, "");
    let (variables, overridden) = (walk.variables, walk.overridden);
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
    foreign::clear_between_requests(&mut tree, &overridden);
    template::convert(&mut tree, &source.names, bundle);
    for one in &mut environments {
        template::environment(one, bundle);
    }
    let elements = elements_in(&mut tree);
    if let Doc::Collection(doc) = Arc::make_mut(&mut tree.doc) {
        add_elements(&elements, &mut doc.variables);
    }
    for one in &mut environments {
        add_elements(&elements, &mut one.variables);
    }
    bundle.environments.extend(environments);
    foreign::hide_secrets(&mut tree, beside, bundle);
    bundle.collections.push(tree);
}

/// Tên các phần tử của mảng mà collection dùng: `{{ _.hosts[0] }}` đã thành `{{hosts.0}}`.
fn elements_in(tree: &mut Tree) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    foreign::each_doc(tree, &mut |_, doc| {
        foreign::each_text(doc, &mut |text| {
            foreign::rewrite(text, "{{", "}}", &mut |inside| {
                let name = inside.split('|').next().unwrap_or_default().trim();
                let is_index = |part: &str| part.parse::<usize>().is_ok();
                if name.split('.').skip(1).any(is_index) {
                    found.insert(name.to_owned());
                }
                None
            });
        });
    });
    found
}

/// Biến của s1post không đọc được vào trong một mảng, nên phần tử được dùng có biến của riêng nó.
fn add_elements(names: &BTreeSet<String>, variables: &mut Vec<VariableDoc>) {
    for name in names {
        let found = variables.iter().find_map(|one| {
            let path = name.strip_prefix(&one.name)?.strip_prefix('.')?;
            let list = one.value.as_ref().filter(|value| value.is_array())?;
            let value = list.pointer(&format!("/{}", path.replace('.', "/")))?;
            let mut element = foreign::variable(name, value.clone());
            element.secret |= one.secret;
            Some(element)
        });
        if let Some(element) = found {
            foreign::add_variable(variables, element);
        }
    }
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
    variables: Vec<VariableDoc>,
    /// Tên các biến có trong môi trường con, thứ sẽ che biến cùng tên của collection.
    elsewhere: HashSet<String>,
    overridden: BTreeSet<String>,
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
                "websocket_request" => {
                    let doc = request::read(child, &at, self.bundle);
                    let mut tree = foreign::socket(doc, self.payloads(&id));
                    tree.id = id_from(&id);
                    found.push(tree);
                }
                "socket_io_request" => self
                    .bundle
                    .note(at, "Socket.IO requests can't be imported yet"),
                _ => {}
            }
        }
        found
    }

    /// The saved messages of a WebSocket.
    fn payloads(&self, request: &str) -> Vec<Sample> {
        let found = self.source.of(request, "websocket_payload");
        found
            .into_iter()
            .map(|payload| Sample {
                name: field_of(payload, "name"),
                mime: field_of(payload, "mode"),
                text: field_of(payload, "value"),
            })
            .collect()
    }

    fn folder(&mut self, group: &Value, id: &str, name: &str, at: &str) -> Tree {
        let mut scripts = Scripts {
            before_request: field_of(group, "preRequestScript"),
            after_response: field_of(group, "afterResponseScript"),
        };
        translate_scripts(&mut scripts, Dialect::Insomnia, at, self.bundle);
        if let Some(data) = group["environment"].as_object() {
            let mut own = vec![];
            flatten("", data, &mut own);
            template::variables(&mut own, &self.source.names, at, self.bundle);
            foreign::folder_variables(
                own,
                &mut self.variables,
                &self.elsewhere,
                &mut self.overridden,
                &mut scripts.before_request,
                at,
                self.bundle,
            );
        }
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
