//! Project thành collection: test suite thành folder, test case thành folder con, mỗi bước một request
//! theo đúng thứ tự chạy. Interface nằm ở folder riêng.

mod call;
mod data;
mod generators;
mod interfaces;
mod request_step;
mod steps;
mod transfers;

use std::{
    collections::{BTreeMap, HashSet},
    sync::Arc,
};

use s1post_store::{AuthDoc, CollectionDoc, Doc, FolderDoc, RunConfig, Tree, id_from};

use super::environment::{self, Service};
use super::{
    expand::{Declared, Expanded, Names, Owner, Scope, expand},
    project::Project,
};
use crate::{
    Beside, Bundle, DataFile,
    legacy::{
        address::Addresses, clash::avoid_environments, report, secrets, variables::Variables,
    },
    xml::Element,
};

pub struct Converter<'a> {
    pub project: &'a Project<'a>,
    pub beside: &'a dyn Beside,
    pub variables: Variables,
    pub addresses: Addresses,
    pub names: Names,
    /// Địa chỉ project được tải về, khi nhập từ web.
    pub from: Option<&'a str>,
    /// Những gì gặp khi đổi `${…}`.
    pub expanded: Expanded,
    pub files: Vec<DataFile>,
    pub runs: Vec<RunConfig>,
    notes: Vec<(String, String)>,
    ids: HashSet<String>,
    /// Những thứ bỏ qua, đếm chung cho cả project.
    skipped: BTreeMap<&'static str, usize>,
    /// Chỗ đang chuyển, để gắn vào lời chú.
    pub place: String,
    /// Test case đang chuyển rồi tới những test case nó đang gọi: (suite, thứ tự).
    calls: Vec<(usize, usize)>,
    /// Service có địa chỉ riêng theo môi trường của ReadyAPI, theo tên interface.
    pub services: BTreeMap<String, Service>,
}

pub fn convert(project: &Project, beside: &dyn Beside) -> Bundle {
    let name = match project.root.value("name") {
        "" => "SoapUI",
        name => name,
    };
    let mut variables = Variables::default();
    let mut declared = declarations(project);
    environment::override_with_active(project, &mut declared);
    let names = Names::assign(&declared, &mut variables);
    let mut converter = Converter {
        project,
        beside,
        variables,
        addresses: Addresses::default(),
        names,
        from: beside.address(),
        expanded: Expanded::default(),
        files: vec![],
        runs: vec![],
        notes: vec![],
        ids: HashSet::new(),
        skipped: BTreeMap::new(),
        calls: vec![],
        place: String::new(),
        services: BTreeMap::new(),
    };
    converter.expand_values();
    converter.services();
    let id = id_from(&format!("soapui {name}"));
    let suites = converter.suites(&id);
    let interfaces = converter.interfaces(&id);
    let children = converter.arrange(&id, suites, interfaces);
    converter.finish(id, name, children)
}

impl Converter<'_> {
    pub fn expand(&mut self, text: &str, scope: &Scope) -> String {
        expand(text, scope, &self.names, &mut self.expanded)
    }

    /// ID suy ra từ tên. SoapUI cho phép nhiều phần tử trùng tên, còn cách chạy đã lưu cần chỉ đúng
    /// từng phần tử.
    fn id(&mut self, text: &str) -> String {
        let mut id = id_from(text);
        let mut number = 2;
        while !self.ids.insert(id.clone()) {
            id = id_from(&format!("{text} {number}"));
            number += 1;
        }
        id
    }

    /// Lời chú về chỗ đang chuyển.
    pub fn note_here(&mut self, text: impl Into<String>) {
        let note = (self.place.clone(), text.into());
        if !self.notes.contains(&note) {
            self.notes.push(note);
        }
    }

    pub fn note(&mut self, text: impl Into<String>) {
        self.notes.push((String::new(), text.into()));
    }

    pub fn skip(&mut self, what: &'static str) {
        *self.skipped.entry(what).or_default() += 1;
    }

    /// Giá trị của property có thể nhắc tới property khác.
    fn expand_values(&mut self) {
        let scope = Scope::default();
        let mut variables = std::mem::take(&mut self.variables.list);
        for variable in &mut variables {
            if let Some(serde_json::Value::String(value)) = &mut variable.value
                && !variable.secret
            {
                *value = self.expand(value, &scope);
            }
        }
        self.variables.list = variables;
    }

    /// Có cả test suite lẫn interface thì interface vào một folder, để chạy riêng phần test được.
    fn arrange(&mut self, id: &str, suites: Vec<Tree>, interfaces: Vec<Tree>) -> Vec<Tree> {
        if suites.is_empty() {
            return interfaces;
        }
        if interfaces.is_empty() {
            return suites;
        }
        self.runs.push(RunConfig {
            name: "Chỉ test suite".into(),
            items: suites.iter().map(|one| one.id.clone()).collect(),
            ..RunConfig::default()
        });
        self.note(
            "Các request mẫu của interface nằm trong folder Interface. Chạy cả collection sẽ gửi cả \
             chúng; muốn chạy đúng bộ test thì chọn \"Chỉ test suite\" trong \"Cách chạy đã lưu\"",
        );
        let mut children = suites;
        children.push(Tree {
            id: id_from(&format!("{id} interfaces")),
            doc: Arc::new(Doc::Folder(FolderDoc {
                name: "Interface".into(),
                ..FolderDoc::default()
            })),
            children: interfaces,
        });
        children
    }

    fn finish(mut self, id: String, name: &str, children: Vec<Tree>) -> Bundle {
        let environments = self.environments();
        for name in std::mem::take(&mut self.expanded.unfilled) {
            if !self.variables.has(&name) {
                self.variables.add(&name, "");
            }
        }
        let project = self.project.root;
        for (what, tag) in [("load test", "loadTest"), ("security test", "securityTest")] {
            let count = std::iter::once(&project)
                .chain(&self.project.loose)
                .flat_map(|one| std::iter::once(*one).chain(one.descendants()))
                .filter(|one| one.name == tag)
                .count();
            if count > 0 {
                self.note(format!("{count} {what} không được chuyển"));
            }
        }
        let mocks = project
            .elements()
            .filter(|one| one.name.ends_with("MockService"))
            .count()
            + project.children_named("mockService").count();
        if mocks > 0 {
            self.note(format!("{mocks} mock service không được chuyển"));
        }
        for (what, count) in std::mem::take(&mut self.skipped) {
            self.note(format!("{count} {what} đang tắt được bỏ qua"));
        }
        if !self.names.renamed.is_empty() {
            let names: Vec<&str> = self.names.renamed.iter().map(String::as_str).collect();
            self.note(format!(
                "property {} có ở nhiều cấp nên biến của cấp dưới mang tên cấp đó ở đầu",
                report::listed(&names)
            ));
        }
        for note in std::mem::take(&mut self.expanded.notes) {
            self.note(note);
        }
        for reason in self.project.broken {
            self.note(format!("Không đọc được {reason}"));
        }
        let mut variables = std::mem::take(&mut self.addresses.variables);
        variables.retain(|one| !self.variables.has(&one.name));
        variables.append(&mut self.variables.list.clone());
        let mut collection = Tree {
            id,
            doc: Arc::new(Doc::Collection(CollectionDoc {
                name: name.to_owned(),
                description: project.child_text("description").trim().to_owned(),
                variables,
                runs: self.runs,
                ..CollectionDoc::default()
            })),
            children,
        };
        hoist_auth(&mut collection);
        let mut files = self.files;
        secrets::sweep(&mut collection, &mut files, &self.variables);
        let mut bundle = Bundle {
            collections: vec![collection],
            environments,
            files,
            ..Bundle::default()
        };
        avoid_environments(&mut bundle, &mut self.variables, self.beside);
        for (place, text) in self.notes {
            bundle.note(place, text);
        }
        report::add(&mut bundle, &self.variables);
        bundle
    }
}

/// Mọi property của project, ở đâu cũng kể.
fn declarations(project: &Project) -> Vec<Declared> {
    let mut found = vec![];
    let mut add = |owner: Owner, label: &str, node: &Element| {
        let properties = node
            .child("properties")
            .into_iter()
            .flat_map(|list| list.children_named("property"));
        for property in properties {
            let name = property.child_text("name").trim().to_owned();
            if !name.is_empty() {
                found.push(Declared {
                    owner: owner.clone(),
                    label: label.to_owned(),
                    name,
                    value: property.child_text("value"),
                });
            }
        }
    };
    add(Owner::Project, "", project.root);
    for (s, suite) in project.suites.iter().enumerate() {
        add(Owner::Suite(s), suite.node.value("name"), suite.node);
        for (c, case) in suite.cases.iter().enumerate() {
            add(Owner::Case(s, c), case.value("name"), case);
            for step in case.children_named("testStep") {
                if step.value("type") == "properties"
                    && let Some(config) = step.child("config")
                {
                    let name = step.value("name");
                    add(Owner::Step(s, c, name.to_owned()), name, config);
                }
            }
        }
    }
    found
}

/// Mọi phần tử trong một folder đăng nhập giống nhau thì đặt ở folder cho gọn, sửa một chỗ là đủ.
fn hoist_auth(tree: &mut Tree) -> Option<AuthDoc> {
    match tree.doc.as_ref() {
        Doc::Request(doc) => return doc.auth.clone(),
        Doc::WebSocket(doc) => return doc.auth.clone(),
        Doc::Grpc(doc) => return doc.auth.clone(),
        Doc::Collection(_)
        | Doc::Folder(_)
        | Doc::Environment(_)
        | Doc::Dataset(_)
        | Doc::Mock(_) => {}
    }
    let mut auths = tree.children.iter_mut().map(hoist_auth).collect::<Vec<_>>();
    let first = auths.pop().flatten()?;
    if !auths.iter().all(|one| one.as_ref() == Some(&first)) {
        return None;
    }
    for child in &mut tree.children {
        set_auth(child, None);
    }
    set_auth(tree, Some(first.clone()));
    Some(first)
}

fn set_auth(tree: &mut Tree, auth: Option<AuthDoc>) {
    match Arc::make_mut(&mut tree.doc) {
        Doc::Request(doc) => doc.auth = auth,
        Doc::WebSocket(doc) => doc.auth = auth,
        Doc::Grpc(doc) => doc.auth = auth,
        Doc::Folder(doc) => doc.auth = auth,
        Doc::Collection(doc) => doc.auth = auth,
        Doc::Environment(_) | Doc::Dataset(_) | Doc::Mock(_) => {}
    }
}
