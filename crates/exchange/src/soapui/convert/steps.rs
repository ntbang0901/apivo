//! Test suite, test case và từng bước theo đúng thứ tự chạy.

use s1post_store::{RequestDoc, Scripts, Tree, id_from};

use super::{
    Converter,
    data::Source,
    generators,
    interfaces::{folder, leaf},
};
use crate::{
    legacy::{script::Script, secrets, variables::Variables},
    soapui::{
        assertions::Checks,
        expand::{Scope, expand},
        rest::find_method,
        transfer::{self, Transfer},
    },
    xml::Element,
};

/// Một request đang dựng: script của nó còn nhận thêm từ các bước đứng sau.
pub(super) struct Draft {
    pub(super) step: String,
    pub(super) doc: RequestDoc,
    pub(super) before: Script,
    pub(super) after: Script,
    /// Code không chuyển được, giữ lại trong mô tả.
    pub(super) kept: Vec<String>,
}

#[derive(Default)]
pub(super) struct Case<'a> {
    pub(super) drafts: Vec<Draft>,
    pub(super) sources: Vec<Source<'a>>,
    /// Transfer và số request đã đứng trước nó.
    pub(super) transfers: Vec<(usize, Transfer)>,
    /// Code đứng trước request đầu tiên.
    pub(super) kept: Vec<String>,
    /// Giá trị bước sinh dữ liệu chờ đặt trước request kế tiếp: (biến, JavaScript).
    pub(super) pending: Vec<(String, String)>,
}

/// Code không chuyển được, giữ lại để đọc nên không được mang theo mật khẩu viết thẳng trong nó.
fn groovy(variables: &mut Variables, title: &str, code: &str) -> String {
    let code = secrets::hide_quoted(variables, code.trim());
    format!("{title}:\n\n```groovy\n{code}\n```")
}

/// Mô tả, rồi các script chạy trước và sau cả bộ.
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
            let id = id_from(&format!("{owner} suite {name}"));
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
                    "setup/teardown script bằng Groovy không chuyển được, code nằm trong mô tả",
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
        let id = id_from(&format!("{owner} case {name}"));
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
                "setup/teardown script bằng Groovy không chuyển được, code nằm trong mô tả",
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
                leaf(&id, doc)
            })
            .collect();
        folder(id.clone(), name, description, children)
    }

    /// Chạy các bước của một test case vào `case`, rồi gắn transfer và phần lấy từ response vào
    /// request của chính nó.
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
                    "chưa lấy được \"{}\" từ response của {}: đặt biến {} bằng tay",
                    wanted.path, wanted.step, wanted.variable
                )),
            }
        }
        scope
    }

    fn step(&mut self, step: &'a Element, scope: &Scope, case: &mut Case<'a>) {
        let name = step.value("name");
        if step.value("disabled") == "true" {
            // Test case được gọi đã đếm bước đang tắt ở chỗ của chính nó.
            if self.calls.len() == 1 {
                self.skip("bước test");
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
                let title = format!("Bước Groovy \"{name}\"");
                let block = groovy(&mut self.variables, &title, &code);
                match case.drafts.last_mut() {
                    Some(draft) => draft.kept.push(block),
                    None => case.kept.push(block),
                }
                self.note_here("bước Groovy không chuyển được, code nằm trong mô tả của request đứng cạnh");
            }
            "datagen" => self.generate(step, case),
            "datasource" => self.data_source(step, config, scope, &mut case.sources),
            "datasourceloop" => self.note_here(
                "vòng lặp theo data source: chạy với file dữ liệu thì cả test case lặp mỗi dòng một vòng",
            ),
            "delay" => {
                let wait = config.child_text("delay");
                self.note_here(format!(
                    "bước nghỉ {} ms chưa chuyển được. Đặt \"Nghỉ giữa hai request\" khi chạy",
                    wait.trim()
                ));
            }
            kind => self.note_here(format!("bước loại \"{kind}\" chưa chuyển được")),
        }
    }

    fn request_step(
        &mut self,
        step: &'a Element,
        config: &'a Element,
        kind: &str,
        scope: &Scope,
    ) -> Option<Draft> {
        let scope = &Scope {
            in_request: true,
            ..scope.clone()
        };
        self.expanded.computed.clear();
        let (call, mut doc) = match kind {
            "request" => {
                let call = config.child("request")?;
                let interface = config.child_text("interface");
                let operation = config.child_text("operation");
                let found = self.operation(interface.trim(), operation.trim());
                (call, self.soap(call, found, scope))
            }
            "restrequest" => {
                let call = config.child("restRequest")?;
                let interface = self.find_interface(config.value("service"));
                let path = config.value("resourcePath");
                let method = config.value("methodName");
                let found = interface.and_then(|one| find_method(one, path, method));
                let (verb, declared) = match found {
                    Some((method, declared)) => (method.value("method"), declared),
                    None => {
                        self.note_here("không tìm thấy resource của bước này, hãy xem lại method");
                        ("GET", vec![])
                    }
                };
                (
                    call,
                    self.rest(call, interface, verb, path, declared, scope),
                )
            }
            _ => {
                let method = config.value("method");
                (config, self.rest(config, None, method, "", vec![], scope))
            }
        };
        let name = step.value("name");
        name.clone_into(&mut doc.name);
        doc.description = step.child_text("description").trim().to_owned();
        let mut after = Script::default();
        let (names, found) = (&self.names, &mut self.expanded);
        let mut change = |text: &str| expand(text, scope, names, found);
        let mut checks = Checks {
            script: &mut after,
            expand: &mut change,
            notes: vec![],
            kept: vec![],
        };
        for assertion in call.children_named("assertion") {
            checks.add(assertion);
        }
        let Checks { notes, kept, .. } = checks;
        for note in notes {
            self.note_here(note);
        }
        let kept = kept
            .iter()
            .map(|(title, code)| groovy(&mut self.variables, title, code))
            .collect();
        // Script của WS-Security chạy trước, transfer đặt biến thì nối vào sau.
        let mut before = Script::default();
        for (variable, script) in self.expanded.computed.drain(..) {
            let variable = serde_json::Value::String(variable);
            before.line(format!("pm.variables.set({variable}, {script});"));
        }
        let prepared = std::mem::take(&mut doc.scripts.before_request);
        if !prepared.is_empty() {
            before.line(prepared);
        }
        Some(Draft {
            step: name.to_owned(),
            doc,
            before,
            after,
            kept,
        })
    }
}
