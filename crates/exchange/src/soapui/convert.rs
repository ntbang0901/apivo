//! A project into a collection: test suites into folders, test cases into subfolders, each step a request
//! in run order. Interfaces go into their own folder.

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
    /// Address the project was downloaded from, when imported from the web.
    pub from: Option<&'a str>,
    /// What was met while rewriting `${…}`.
    pub expanded: Expanded,
    pub files: Vec<DataFile>,
    pub runs: Vec<RunConfig>,
    notes: Vec<(String, String)>,
    ids: HashSet<String>,
    /// Things skipped, counted across the whole project.
    skipped: BTreeMap<&'static str, usize>,
    /// The place being converted, to attach to notes.
    pub place: String,
    /// The test case being converted, then the ones it is calling: (suite, index).
    calls: Vec<(usize, usize)>,
    /// Services with their own address per ReadyAPI environment, by interface name.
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

    /// An ID derived from the name. SoapUI allows duplicate names, while saved runs need to point at exactly
    /// one item.
    fn id(&mut self, text: &str) -> String {
        let mut id = id_from(text);
        let mut number = 2;
        while !self.ids.insert(id.clone()) {
            id = id_from(&format!("{text} {number}"));
            number += 1;
        }
        id
    }

    /// A note about the place being converted.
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

    /// A property value may refer to another property.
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

    /// With both test suites and interfaces, interfaces go into a folder so the tests can run on their own.
    fn arrange(&mut self, id: &str, suites: Vec<Tree>, interfaces: Vec<Tree>) -> Vec<Tree> {
        if suites.is_empty() {
            return interfaces;
        }
        if interfaces.is_empty() {
            return suites;
        }
        self.runs.push(RunConfig {
            name: "Test suites only".into(),
            items: suites.iter().map(|one| one.id.clone()).collect(),
            ..RunConfig::default()
        });
        self.note(
            "The sample requests of the interfaces are in the Interface folder. Running the whole collection sends \
            them too; to run just the tests, choose \"Test suites only\" under \"Saved configurations\""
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
                self.note(format!("{what} entries not converted: {count}"));
            }
        }
        let mocks = project
            .elements()
            .filter(|one| one.name.ends_with("MockService"))
            .count()
            + project.children_named("mockService").count();
        if mocks > 0 {
            self.note(format!("mock services not converted: {mocks}"));
        }
        for (what, count) in std::mem::take(&mut self.skipped) {
            self.note(format!("disabled {what} entries skipped: {count}"));
        }
        if !self.names.renamed.is_empty() {
            let names: Vec<&str> = self.names.renamed.iter().map(String::as_str).collect();
            self.note(format!(
                "property {} exists at several levels, so variables of the lower levels are prefixed with the level name",
                report::listed(&names)
            ));
        }
        for note in std::mem::take(&mut self.expanded.notes) {
            self.note(note);
        }
        for reason in self.project.broken {
            self.note(format!("Could not read {reason}"));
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

/// Every property of the project, wherever it is.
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

/// When every request of a folder signs in the same way, set it on the folder so there is one place to edit.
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
