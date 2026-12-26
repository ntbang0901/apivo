//! Thread Group và controller thành folder, HTTP Request thành request, với mọi thứ JMeter áp theo
//! phạm vi của cây.

use std::{collections::BTreeMap, sync::Arc};

use s1post_store::{CollectionDoc, Doc, FolderDoc, RunConfig, Scripts, Tree, id_from};

use super::{
    elements::Checks,
    functions::{self, Found, expand},
    load::load_plan,
    plan::{Node, items, prop},
    sampler::{self, Defaults, Inherited, Login},
};
use crate::{
    Beside, Bundle, DataFile,
    legacy::{
        address::Addresses,
        script::Script,
        secrets,
        table::{Table, data_path, split},
        variables::Variables,
    },
};

pub struct Converter<'a> {
    pub variables: Variables,
    pub addresses: Addresses,
    pub found: Found,
    beside: &'a dyn Beside,
    files: Vec<DataFile>,
    runs: Vec<RunConfig>,
    notes: Vec<(String, String)>,
    disabled: usize,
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
        runs: vec![],
        notes: vec![],
        disabled: 0,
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

    /// Cách chạy theo cấu hình tải của một Thread Group.
    fn suggest_run(&mut self, plan: &Node, group: &Node, id: &str) {
        let Some(mut run) = load_plan(group).and_then(|load| load.suggested_run()) else {
            return;
        };
        run.items = vec![id.to_owned()];
        // Timer đặt thẳng ở Test Plan hay ở nhóm áp cho mọi request của nhóm.
        run.delay_ms = [plan, group]
            .iter()
            .flat_map(|level| &level.children)
            .filter(|node| node.is_on() && node.kind() == "ConstantTimer")
            .filter_map(|node| {
                let delay = prop(node.element, "ConstantTimer.delay");
                delay.trim().parse::<u32>().ok()
            })
            .fold(0, u32::saturating_add);
        self.runs.push(run);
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

    fn sample<'t>(
        &mut self,
        node: &'t Node<'t>,
        outer: &Scope<'t>,
        id: String,
        name: &str,
    ) -> Tree {
        let mut scope = outer.clone();
        for child in &node.children {
            if child.is_on() {
                self.configure(child, &mut scope, &id);
            } else {
                self.disabled += 1;
            }
        }
        self.found.setup.clear();
        let inherited = Inherited {
            defaults: &scope.defaults,
            headers: &scope.headers,
            logins: &scope.logins,
        };
        let mut doc = self.request(node.element, &inherited);
        doc.name = name.to_owned();
        doc.description = prop(node.element, "TestPlan.comments").trim().to_owned();
        let (mut before, mut after) = (Script::default(), Script::default());
        for line in std::mem::take(&mut self.found.setup) {
            before.line(line);
        }
        // JMeter tự coi mã từ 400 là hỏng, trừ khi assertion bảo bỏ qua mã trạng thái.
        let ignores_status = scope
            .assertions
            .iter()
            .any(|one| prop(one.element, "Assertion.assume_success") == "true");
        if !ignores_status {
            after.test(
                "Request thành công",
                "pm.expect(pm.response.code).to.be.below(400);",
            );
        }
        let mut checks = Checks {
            before: &mut before,
            after: &mut after,
            found: &mut self.found,
            notes: vec![],
            kept: vec![],
        };
        for one in &scope.before {
            match one.kind() {
                "JSR223PreProcessor" | "BeanShellPreProcessor" => checks.code(one, false),
                kind => checks
                    .notes
                    .push(format!("pre-processor {kind} chưa chuyển được")),
            }
        }
        for one in &scope.extractors {
            checks.extractor(one);
        }
        for one in &scope.assertions {
            checks.assertion(one);
        }
        let Checks { notes, kept, .. } = checks;
        for note in notes {
            self.note_here(note);
        }
        for block in kept {
            doc.description = format!("{}\n\n{block}", doc.description).trim().to_owned();
        }
        // Biến mà hàm `__…` trong assertion cần.
        for line in std::mem::take(&mut self.found.setup) {
            before.line(line);
        }
        doc.scripts = Scripts {
            before_request: before.finish(),
            after_response: after.finish(),
        };
        Tree {
            id,
            doc: Arc::new(Doc::Request(Box::new(doc))),
            children: vec![],
        }
    }

    fn controller_note(&mut self, node: &Node) {
        let element = node.element;
        let text = match node.kind() {
            "LoopController" => {
                let loops = prop(element, "LoopController.loops");
                if loops.trim() == "1" {
                    return;
                }
                format!(
                    "Loop Controller lặp {} lần: app chưa lặp riêng một folder",
                    loops.trim()
                )
            }
            "IfController" => format!(
                "điều kiện của If Controller chưa chuyển được, request trong folder luôn chạy: {}",
                prop(element, "IfController.condition").trim()
            ),
            "WhileController" => format!(
                "điều kiện của While Controller chưa chuyển được, request trong folder chạy một lần: {}",
                prop(element, "WhileController.condition").trim()
            ),
            "ForeachController" => {
                "ForEach Controller chưa chuyển được, request trong folder chạy một lần".into()
            }
            "OnceOnlyController" => "Once Only Controller: app chạy folder này ở mọi vòng".into(),
            "RandomController"
            | "RandomOrderController"
            | "ThroughputController"
            | "InterleaveControl"
            | "SwitchController"
            | "CriticalSectionController" => format!(
                "{} chọn hoặc đổi thứ tự request; app chạy lần lượt mọi request",
                node.kind()
            ),
            "ModuleController" | "IncludeController" => format!(
                "{} gọi phần test ở chỗ khác, app chưa chuyển được",
                node.kind()
            ),
            "TestFragmentController" => {
                "Test Fragment: JMeter chỉ chạy nó khi được gọi tới, còn app chạy như một folder"
                    .into()
            }
            _ => return,
        };
        self.note_here(text);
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

    /// Mô tả folder: lời chú và cấu hình tải.
    fn about(&mut self, node: &Node) -> String {
        let mut parts = vec![prop(node.element, "TestPlan.comments").trim().to_owned()];
        if let Some(plan) = load_plan(node) {
            let text = format!("Cấu hình tải trong JMeter: {}.", plan.describe());
            let how = match plan.suggested_run() {
                Some(run) => format!(
                    "chọn \"{}\" trong \"Cách chạy đã lưu\" để chạy đủ số vòng; thời gian tăng dần không chuyển được",
                    run.name
                ),
                None => "khi chạy collection thì đặt số vòng ở phần chạy".into(),
            };
            self.note_here(format!("{text} App chưa chạy đo tải, {how}"));
            parts.push(text);
        }
        parts.retain(|part| !part.is_empty());
        parts.join("\n\n")
    }

    /// CSV Data Set: đọc được file cạnh test plan thì chép vào workspace kèm dòng tiêu đề.
    fn csv(&mut self, node: &Node, owner: &str) {
        let element = node.element;
        let written = prop(element, "filename");
        let written = written.trim();
        let file = written
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or_default()
            .to_owned();
        let names: Vec<String> = prop(element, "variableNames")
            .split(',')
            .map(|name| name.trim().to_owned())
            .filter(|name| !name.is_empty())
            .collect();
        let delimiter = match prop(element, "delimiter").as_str() {
            "\\t" => '\t',
            text => text.chars().next().unwrap_or(','),
        };
        let columns = if names.is_empty() {
            "cột ghi ở dòng đầu của file".to_owned()
        } else {
            format!("các cột {}", names.join(", "))
        };
        let read = (!file.is_empty() && !file.contains("${"))
            .then(|| self.beside.read(&file).ok())
            .flatten();
        let Some(bytes) = read else {
            let header = if names.is_empty() {
                String::new()
            } else {
                format!(". File cần có dòng đầu là {}", names.join(","))
            };
            self.note_here(format!(
                "CSV Data Set đọc file {written}: chọn file này khi chạy collection ({columns}){header}"
            ));
            return;
        };
        let text = crate::decode(&bytes).into_owned();
        let mut lines = text.lines().filter(|line| !line.is_empty());
        let skips_first = prop(element, "ignoreFirstLine") == "true";
        let header = match (names.is_empty(), skips_first) {
            (true, _) => lines
                .next()
                .map(|line| split(line, delimiter))
                .unwrap_or_default(),
            (false, true) => {
                lines.next();
                names
            }
            (false, false) => names,
        };
        let rows = lines.map(|line| split(line, delimiter)).collect();
        let table = Table::new(header, Ok(rows));
        let Some(csv) = table.csv() else {
            let reason = table.rows.err().unwrap_or_default();
            self.note_here(format!("CSV Data Set đọc file {file}: {reason}"));
            return;
        };
        let path = data_path(file.trim_end_matches(".csv"), &self.files);
        self.note_here(format!(
            "dữ liệu của {file} được chép vào {path}. Để chạy với dữ liệu đó, chọn \"Dữ liệu {file}\" trong \"Cách chạy đã lưu\""
        ));
        if !table.hidden.is_empty() {
            table.declare_hidden(&mut self.variables);
            self.note_here(table.hidden_note());
        }
        self.runs.push(RunConfig {
            name: format!("Dữ liệu {file}"),
            // Đặt ở cấp Test Plan thì dùng cho cả collection.
            items: vec![owner.to_owned()],
            data: path.clone(),
            ..RunConfig::default()
        });
        self.files.push(DataFile { path, text: csv });
    }

    fn finish(
        mut self,
        id: String,
        name: &str,
        description: String,
        children: Vec<Tree>,
    ) -> Bundle {
        functions::declare_properties(&mut self.found, &mut self.variables);
        for run in &mut self.runs {
            run.items.retain(|item| *item != id);
        }
        // Cách chạy gợi ý dùng file dữ liệu của chính nhóm đó, hoặc file đặt ở Test Plan.
        let data: Vec<(Vec<String>, String)> = self
            .runs
            .iter()
            .filter(|run| !run.data.is_empty())
            .map(|run| (run.items.clone(), run.data.clone()))
            .collect();
        for run in self.runs.iter_mut().filter(|run| run.data.is_empty()) {
            let own = data.iter().find(|(items, _)| *items == run.items);
            let shared = data.iter().find(|(items, _)| items.is_empty());
            if let Some((_, path)) = own.or(shared) {
                run.data.clone_from(path);
            }
        }
        let mut variables = std::mem::take(&mut self.addresses.variables);
        variables.retain(|one| !self.variables.has(&one.name));
        variables.append(&mut self.variables.list.clone());
        let mut collection = Tree {
            id,
            doc: Arc::new(Doc::Collection(CollectionDoc {
                name: name.to_owned(),
                description: description.trim().to_owned(),
                variables,
                runs: self.runs,
                ..CollectionDoc::default()
            })),
            children,
        };
        let mut files = self.files;
        secrets::sweep(&mut collection, &mut files, &self.variables);
        let mut bundle = Bundle {
            collections: vec![collection],
            files,
            ..Bundle::default()
        };
        if self.disabled > 0 {
            bundle.note(
                "",
                format!("{} phần tử đang tắt được bỏ qua", self.disabled),
            );
        }
        for (place, text) in self.notes {
            bundle.note(place, text);
        }
        for text in self.found.notes {
            bundle.note("", text);
        }
        bundle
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
