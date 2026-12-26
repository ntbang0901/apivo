//! Thread Group và controller thành folder, HTTP Request thành request, với mọi thứ JMeter áp theo
//! phạm vi của cây.

use std::{collections::BTreeMap, sync::Arc};

use s1post_store::{Doc, FolderDoc, RunConfig, Tree, id_from};

mod data;
mod finish;
mod groups;
mod sample;

use data::Rows;

use super::{
    functions::{Found, expand},
    plan::{Node, items, prop},
    load::Values,
    sampler::{self, Defaults, Login},
};
use crate::{
    Beside, Bundle, DataFile,
    legacy::{address::Addresses, variables::Variables},
};

pub struct Converter<'a> {
    pub variables: Variables,
    pub addresses: Addresses,
    pub found: Found,
    beside: &'a dyn Beside,
    files: Vec<DataFile>,
    sources: Vec<Rows>,
    runs: Vec<RunConfig>,
    notes: Vec<(String, String)>,
    disabled: usize,
    values: Values,
    /// Đường dẫn tên tới chỗ đang chuyển.
    place: String,
}

/// Những gì một cấp của cây áp cho mọi request bên trong.
#[derive(Clone, Default)]
struct Scope<'t> {
    headers: Vec<(String, String)>,
    defaults: Defaults,
    logins: Vec<Login>,
    before: Vec<&'t Node<'t>>,
    extractors: Vec<&'t Node<'t>>,
    assertions: Vec<&'t Node<'t>>,
}

pub fn convert(plan: &Node, beside: &dyn Beside) -> Bundle {
    let name = match plan.name() {
        "" => "JMeter",
        name => name,
    };
    let mut converter = Converter {
        variables: Variables::default(),
        addresses: Addresses::default(),
        found: Found::default(),
        beside,
        files: vec![],
        sources: vec![],
        runs: vec![],
        notes: vec![],
        disabled: 0,
        values: Values::of(plan),
        place: String::new(),
    };
    let id = id_from(&format!("jmeter {name}"));
    for one in items(
        plan.element,
        "TestPlan.user_defined_variables",
        "Arguments.arguments",
    ) {
        converter.variable(one);
    }
    let mut children = converter.level(plan, &Scope::default(), &id);
    // Setup Thread Group chạy trước mọi thứ, tearDown chạy sau cùng.
    let order: BTreeMap<String, u8> = plan
        .children
        .iter()
        .filter_map(|node| {
            let rank = match node.kind() {
                "SetupThreadGroup" => 0,
                "PostThreadGroup" => 2,
                _ => return None,
            };
            Some((node.name().to_owned(), rank))
        })
        .collect();
    children.sort_by_key(|child| order.get(child.doc.name()).copied().unwrap_or(1));
    converter.finish(id, name, prop(plan.element, "TestPlan.comments"), children)
}

fn is_controller(kind: &str) -> bool {
    kind.ends_with("Controller") || kind.ends_with("ThreadGroup") || kind == "InterleaveControl"
}

impl<'a> Converter<'a> {
    pub fn note_here(&mut self, text: impl Into<String>) {
        let note = (self.place.clone(), text.into());
        if !self.notes.contains(&note) {
            self.notes.push(note);
        }
    }

    fn variable(&mut self, argument: &crate::xml::Element) {
        let name = prop(argument, "Argument.name");
        if name.trim().is_empty() {
            return;
        }
        let value = expand(&prop(argument, "Argument.value"), &mut self.found);
        if !self.variables.has(&name) {
            self.variables.add(&name, &value);
        }
    }

    /// Các con của một phần tử: cấu hình áp cho cả cấp, sampler và controller theo thứ tự.
    fn level<'t>(&mut self, parent: &'t Node<'t>, outer: &Scope<'t>, owner: &str) -> Vec<Tree> {
        let mut scope = outer.clone();
        for node in &parent.children {
            if node.is_on() {
                self.configure(node, &mut scope, owner);
            }
        }
        let mut found = vec![];
        let mut taken: BTreeMap<String, usize> = BTreeMap::new();
        for node in &parent.children {
            if !node.is_on() {
                self.disabled += 1;
                continue;
            }
            let kind = node.kind();
            let name = match node.name() {
                "" => kind,
                name => name,
            };
            let count = taken.entry(name.to_owned()).or_default();
            *count += 1;
            let id = id_from(&format!("{owner} {name} {count}"));
            let outside = self.place.clone();
            self.place = match outside.as_str() {
                "" => name.to_owned(),
                outside => format!("{outside} / {name}"),
            };
            if matches!(kind, "HTTPSamplerProxy" | "HTTPSampler" | "HTTPSampler2") {
                found.push(self.sample(node, &scope, id, name));
            } else if is_controller(kind) {
                self.controller_note(node);
                let children = self.level(node, &scope, &id);
                if !children.is_empty() {
                    self.suggest_run(parent, node, &id);
                    found.push(folder(id, name, self.about(node), children));
                }
            } else {
                self.other(node);
            }
            self.place = outside;
        }
        found
    }

    /// Phần tử không phải sampler hay controller: áp vào phạm vi.
    fn configure<'t>(&mut self, node: &'t Node<'t>, scope: &mut Scope<'t>, owner: &str) {
        let element = node.element;
        match node.kind() {
            "HeaderManager" => {
                sampler::merge_headers(&mut scope.headers, sampler::headers(element))
            }
            "AuthManager" => scope
                .logins
                .splice(0..0, sampler::logins(element))
                .for_each(drop),
            "ConfigTestElement" if element.value("guiclass") == "HttpDefaultsGui" => {
                scope.defaults.add(element);
            }
            "Arguments" => {
                for one in items(element, "", "Arguments.arguments") {
                    self.variable(one);
                }
            }
            "CSVDataSet" => self.csv(node, owner),
            "UserParameters" | "CounterConfig" | "RandomVariableConfig" => {
                self.note_here(format!(
                    "{} \"{}\" chưa chuyển được",
                    node.kind(),
                    node.name()
                ));
            }
            "KeystoreConfig" => self.note_here(
                "test plan dùng chứng chỉ client (Keystore Configuration): thêm chứng chỉ trong Cài đặt \
                 rồi mới gửi được",
            ),
            "CookieManager" => {
                if !items(element, "", "CookieManager.cookies").is_empty() {
                    self.note_here("cookie đặt sẵn trong Cookie Manager không được chuyển");
                }
            }
            kind if kind.ends_with("PreProcessor") || kind.ends_with("Modifier") => {
                scope.before.push(node);
            }
            kind if kind.ends_with("PostProcessor") || kind.ends_with("Extractor") => {
                scope.extractors.push(node);
            }
            kind if kind.ends_with("Assertion") => scope.assertions.push(node),
            "ConstantTimer" => {
                let delay = prop(element, "ConstantTimer.delay");
                self.note_here(format!(
                    "Constant Timer nghỉ {} ms chưa đặt được vào request. Đặt \"Nghỉ giữa hai request\" khi chạy",
                    delay.trim()
                ));
            }
            kind if kind.ends_with("Timer") => {
                self.note_here(format!("{kind} \"{}\" chưa chuyển được", node.name()));
            }
            _ => {}
        }
    }

    /// Sampler khác HTTP và những thứ không chạy được.
    fn other(&mut self, node: &Node) {
        let kind = node.kind();
        match kind {
            "DebugSampler" => {}
            "JSR223Sampler" | "BeanShellSampler" => {
                self.note_here(format!("{kind} không phải HTTP nên không chuyển được"));
            }
            kind if kind.ends_with("Sampler") || kind == "TestAction" || kind == "SoapSampler" => {
                self.note_here(format!("{kind} chưa chuyển được"));
            }
            _ => {}
        }
    }
}

fn folder(id: String, name: &str, description: String, children: Vec<Tree>) -> Tree {
    Tree {
        id,
        doc: Arc::new(Doc::Folder(FolderDoc {
            name: name.to_owned(),
            description,
            ..FolderDoc::default()
        })),
        children,
    }
}
