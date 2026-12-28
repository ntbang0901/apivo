//! Test suites, test cases and steps in run order.

use s1post_store::{RequestDoc, Scripts, Tree};

use super::{Converter, data::Source, generators, interfaces::folder};
use crate::{
    legacy::{script::Script, secrets, variables::Variables},
    soapui::{
        expand::Scope,
        transfer::{self, Transfer},
    },
    xml::Element,
};

/// A request being built: later steps may still add to its scripts.
pub(super) struct Draft {
    pub(super) step: String,
    pub(super) doc: RequestDoc,
    pub(super) before: Script,
    pub(super) after: Script,
    /// Code that could not be converted, kept in the description.
    pub(super) kept: Vec<String>,
}

#[derive(Default)]
pub(super) struct Case<'a> {
    pub(super) drafts: Vec<Draft>,
    pub(super) sources: Vec<Source<'a>>,
    /// A transfer and the number of requests before it.
    pub(super) transfers: Vec<(usize, Transfer)>,
    /// Code that comes before the first request.
    pub(super) kept: Vec<String>,
    /// Values from data generator steps waiting to be set before the next request: (variable, JavaScript).
    pub(super) pending: Vec<(String, String)>,
}

/// Code that could not be converted, kept for reading, so it must not carry the passwords written in it.
pub(super) fn groovy(variables: &mut Variables, title: &str, code: &str) -> String {
    let code = secrets::hide_quoted(variables, code.trim());
    format!("{title}:\n\n```groovy\n{code}\n```")
}

/// The description, then the scripts that run before and after the whole set.
fn about(variables: &mut Variables, node: &Element) -> (String, bool) {
    let mut parts = vec![node.child_text("description").trim().to_owned()];
    let mut has_code = false;
    for (tag, title) in [
        ("setupScript", "Setup Script"),
        ("tearDownScript", "TearDown Script"),
    ] {
        let code = node.child_text(tag);
        if !code.trim().is_empty() {
            parts.push(groovy(variables, title, &code));
            has_code = true;
        }
    }
    parts.retain(|part| !part.is_empty());
    (parts.join("\n\n"), has_code)
}

impl<'a> Converter<'a> {
    pub(super) fn suites(&mut self, owner: &str) -> Vec<Tree> {
        let mut found = vec![];
        for index in 0..self.project.suites.len() {
            let suite = &self.project.suites[index];
            let (node, cases) = (suite.node, suite.cases.clone());
            if node.value("disabled") == "true" {
                self.skip("test suite");
                continue;
            }
            let name = node.value("name");
            let id = self.id(&format!("{owner} suite {name}"));
            let mut children = vec![];
            for (number, case) in cases.into_iter().enumerate() {
                if case.value("disabled") == "true" {
                    self.skip("test case");
                    continue;
                }
                children.push(self.case(&id, name, index, number, case));
            }
            self.place = name.to_owned();
            let (description, has_code) = about(&mut self.variables, node);
            if has_code {
                self.note_here(
                    "the Groovy setup/teardown script could not be converted; the code is in the \
                     description",
                );
            }
            found.push(folder(id, name, description, children));
        }
        found
    }

    fn case(
        &mut self,
        owner: &str,
        suite_name: &str,
        suite: usize,
        number: usize,
        node: &'a Element,
    ) -> Tree {
        let name = node.value("name");
        let id = self.id(&format!("{owner} case {name}"));
        let place = format!("{suite_name} / {name}");
        let mut case = Case::default();
        self.expanded.from_responses.clear();
        self.expanded.serial = 0;
        self.calls = vec![(suite, number)];
        let scope = self.walk(node, suite, number, &place, &mut case);
        self.place.clone_from(&place);
        self.data_file(std::mem::take(&mut case.sources), &scope, &id, name);
        let (mut description, has_code) = about(&mut self.variables, node);
        if has_code {
            self.note_here(
                "the Groovy setup/teardown script could not be converted; the code is in the \
                 description",
            );
        }
        for block in case.kept {
            description = format!("{description}\n\n{block}").trim().to_owned();
        }
        let children = case
            .drafts
            .into_iter()
            .map(|draft| {
                let mut doc = draft.doc;
                for block in draft.kept {
                    doc.description = format!("{}\n\n{block}", doc.description).trim().to_owned();
                }
                doc.scripts = Scripts {
                    before_request: draft.before.finish(),
                    after_response: draft.after.finish(),
                };
                self.leaf(&id, doc)
            })
            .collect();
        folder(id.clone(), name, description, children)
    }

    /// Run the steps of a test case into `case`, then attach transfers and response reads to their own
    /// requests.
    pub(super) fn walk(
        &mut self,
        node: &'a Element,
        suite: usize,
        number: usize,
        place: &str,
        case: &mut Case<'a>,
    ) -> Scope {
        let steps: Vec<&Element> = node.children_named("testStep").collect();
        let of_type = |wanted: &[&str]| {
            steps
                .iter()
                .filter(|step| wanted.contains(&step.value("type")))
                .map(|step| step.value("name").to_owned())
                .collect::<Vec<_>>()
        };
        let scope = Scope {
            suite: Some(suite),
            case: Some((suite, number)),
            properties: of_type(&["properties"]),
            sources: of_type(&["datasource"]),
            steps: of_type(&["request", "restrequest", "httprequest"]),
            computing: of_type(&["groovy", "datagen"]),
            generated: generators::generated(&steps),
            calls: self.called(&steps),
            case_name: node.value("name").to_owned(),
            in_request: false,
        };
        for step in steps {
            self.place = format!("{place} / {}", step.value("name"));
            self.step(step, &scope, case);
        }
        self.place = place.to_owned();
        for (position, one) in std::mem::take(&mut case.transfers) {
            self.transfer(&one, position, case, &scope);
        }
        for wanted in std::mem::take(&mut self.expanded.from_responses) {
            let Some(draft) = case.drafts.iter_mut().find(|one| one.step == wanted.step) else {
                continue;
            };
            match transfer::from_response(&mut draft.after, &wanted.path) {
                Some(value) => draft.after.set(&wanted.variable, &value),
                None => self.note_here(format!(
                    "could not read \"{}\" from the response of {}: set variable {} by hand",
                    wanted.path, wanted.step, wanted.variable
                )),
            }
        }
        scope
    }

    fn step(&mut self, step: &'a Element, scope: &Scope, case: &mut Case<'a>) {
        let name = step.value("name");
        if step.value("disabled") == "true" {
            // A called test case has already counted its disabled steps where it is.
            if self.calls.len() == 1 {
                self.skip("test step");
            }
            return;
        }
        let Some(config) = step.child("config") else {
            return;
        };
        let kind = step.value("type");
        match kind {
            "request" | "restrequest" | "httprequest" => {
                if let Some(draft) = self.request_step(step, config, kind, scope) {
                    case.add(draft);
                }
            }
            "properties" => {}
            "calltestcase" => self.call(step, config, scope, case),
            "transfer" => {
                let position = case.drafts.len();
                case.transfers
                    .extend(transfer::read(config).into_iter().map(|one| (position, one)));
            }
            "groovy" if self.generate_result(step, case) => {}
            "groovy" => {
                let code = config.child_text("script");
                if code.trim().is_empty() {
                    return;
                }
                let title = format!("Groovy step \"{name}\"");
                let block = groovy(&mut self.variables, &title, &code);
                match case.drafts.last_mut() {
                    Some(draft) => draft.kept.push(block),
                    None => case.kept.push(block),
                }
                self.note_here("the Groovy step could not be converted; the code is in the \
                                description of the request next to it");
            }
            "datagen" => self.generate(step, case),
            "datasource" => self.data_source(step, config, scope, &mut case.sources),
            "datasourceloop" => self.note_here(
                "data source loop: running with the data file repeats the whole test case once per row",
            ),
            "delay" => {
                let wait = config.child_text("delay");
                self.note_here(format!(
                    "the {} ms delay step could not be converted. Set \"Delay between requests\" when running",
                    wait.trim()
                ));
            }
            kind => self.note_here(format!("step of type \"{kind}\" could not be converted")),
        }
    }
}
