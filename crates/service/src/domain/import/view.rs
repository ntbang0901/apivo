//! Bản kế hoạch dưới dạng giao diện vẽ được, đối chiếu với những gì workspace đang có.

use s1post_exchange::{Bundle, ENVIRONMENT_ID, Note, OptionSpec};
use s1post_store::{Doc, EnvironmentDoc, GLOBALS, Kind, RequestDoc, Tree, VariableDoc, Workspace};
use serde::Serialize;
use serde_json::{Map, Value};
use ts_rs::TS;

use super::plan::{Plan, Row};

/// Collection lớn có hàng nghìn request; xem trước chừng này là đủ nhận ra nó.
const OUTLINE: usize = 300;
const NAMED_IGNORED: usize = 200;

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) struct ImportPlan {
    files: Vec<ImportFile>,
    /// File không nhận ra trong thư mục hay file nén. Chỉ gồm những tên đầu tiên.
    ignored: Vec<String>,
    ignored_count: usize,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) struct ImportFile {
    id: String,
    /// Trống khi là chữ dán vào.
    name: String,
    /// Đường dẫn trên máy này. Có thì mới theo dõi được file.
    path: Option<String>,
    format: Option<&'static str>,
    format_name: Option<&'static str>,
    error: Option<ImportError>,
    /// Tên collection đã giữ mọi biến của file `.env` này.
    covered_by: Option<String>,
    options: &'static [OptionSpec],
    #[ts(type = "Record<string, JsonValue>")]
    chosen: Map<String, Value>,
    counts: ImportCounts,
    collections: Vec<FoundCollection>,
    requests: Vec<OutlineNode>,
    environments: Vec<FoundEnvironment>,
    globals: Vec<FoundGlobal>,
    notes: Vec<ImportNote>,
    /// Số lời chú không nằm trong `notes` vì đã quá nhiều.
    unlisted: usize,
}

#[derive(Serialize, TS)]
struct ImportError {
    message: String,
    line: Option<usize>,
    column: Option<usize>,
}

#[derive(Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct ImportCounts {
    collections: usize,
    folders: usize,
    requests: usize,
    examples: usize,
    environments: usize,
    variables: usize,
    header_presets: usize,
}

#[derive(Serialize, TS)]
struct ImportNote {
    /// Tên phần tử mà lời này nói tới, trống khi nói về cả file.
    place: String,
    text: String,
}

/// Phần tử đang có trong workspace mà bản nhập có thể thay.
#[derive(Serialize, TS)]
struct Clash {
    id: String,
    name: String,
}

#[derive(Serialize, TS)]
struct FoundCollection {
    name: String,
    clash: Option<Clash>,
    outline: Vec<OutlineNode>,
    /// Số phần tử không gửi kèm vì collection quá lớn.
    more: usize,
}

#[derive(Serialize, TS)]
struct OutlineNode {
    kind: Kind,
    name: String,
    /// Chỉ có ở request.
    method: Option<String>,
    children: Vec<OutlineNode>,
}

#[derive(Serialize, TS)]
struct FoundEnvironment {
    name: String,
    clash: Option<Clash>,
    variables: Vec<FoundVariable>,
}

#[derive(Serialize, TS)]
struct FoundVariable {
    name: String,
    /// Chỉ có ở file `.env`, vì chỉ ở đó người dùng sửa được giá trị trước khi nhập.
    value: Option<String>,
    secret: bool,
}

#[derive(Serialize, TS)]
struct FoundGlobal {
    name: String,
    /// Workspace đã có biến toàn cục cùng tên.
    exists: bool,
}

pub(super) fn plan(plan: &Plan, files: &Workspace) -> ImportPlan {
    let names = plan.environment_names();
    ImportPlan {
        files: plan
            .rows
            .iter()
            .map(|row| file(row, &names[&*row.id], files))
            .collect(),
        ignored: plan.ignored.iter().take(NAMED_IGNORED).cloned().collect(),
        ignored_count: plan.ignored.len(),
    }
}

pub(super) fn one(plan: &Plan, id: &str, files: &Workspace) -> Option<ImportFile> {
    let row = plan.rows.iter().find(|row| row.id == id)?;
    Some(file(row, &plan.environment_names()[id], files))
}

fn file(row: &Row, environment_names: &[String], files: &Workspace) -> ImportFile {
    let empty = Bundle::default();
    let (bundle, error) = match &row.outcome {
        Ok(bundle) => (bundle, None),
        Err(error) => (
            &empty,
            Some(ImportError {
                message: error.message.clone(),
                line: error.at.map(|(line, _)| line),
                column: error.at.map(|(_, column)| column),
            }),
        ),
    };
    let known = globals(files);
    ImportFile {
        id: row.id.clone(),
        name: row.name.clone(),
        path: row.disk_path().map(|path| path.display().to_string()),
        format: row.format.map(|format| format.id()),
        format_name: row.format.map(|format| format.name()),
        error,
        covered_by: row.covered_by.clone(),
        options: row
            .format
            .map(|format| format.options())
            .unwrap_or_default(),
        chosen: row.options.clone(),
        counts: count(bundle),
        collections: bundle
            .collections
            .iter()
            .map(|tree| collection(tree, files))
            .collect(),
        requests: bundle
            .requests
            .iter()
            .map(request)
            .chain(bundle.others.iter().map(|doc| other(doc, vec![])))
            .take(OUTLINE)
            .collect(),
        environments: bundle
            .environments
            .iter()
            .zip(environment_names)
            .map(|(doc, name)| FoundEnvironment {
                name: name.clone(),
                clash: same_environment(doc, name, files).map(|id| clash(id, files)),
                variables: doc
                    .variables
                    .iter()
                    .map(|variable| found(variable, row.is_dotenv()))
                    .collect(),
            })
            .collect(),
        globals: bundle
            .globals
            .iter()
            .map(|variable| FoundGlobal {
                name: variable.name.clone(),
                exists: known.iter().any(|one| one.name == variable.name),
            })
            .collect(),
        notes: bundle.notes.iter().map(note).collect(),
        unlisted: bundle.unlisted,
    }
}

fn note(note: &Note) -> ImportNote {
    ImportNote {
        place: note.place.clone(),
        text: note.text.clone(),
    }
}

fn found(variable: &VariableDoc, is_dotenv: bool) -> FoundVariable {
    let value = variable.value.as_ref().filter(|_| is_dotenv);
    FoundVariable {
        name: variable.name.clone(),
        value: value.map(s1post_core::value_to_text),
        secret: variable.secret,
    }
}

fn count(bundle: &Bundle) -> ImportCounts {
    let mut counts = ImportCounts {
        collections: bundle.collections.len(),
        environments: bundle.environments.len(),
        header_presets: bundle.header_presets.len(),
        variables: bundle.globals.len()
            + bundle
                .environments
                .iter()
                .map(|one| one.variables.len())
                .sum::<usize>(),
        ..ImportCounts::default()
    };
    let mut add = |doc: &RequestDoc| {
        counts.requests += 1;
        counts.examples += doc.examples.len();
    };
    bundle.requests.iter().for_each(&mut add);
    let mut folders = 0;
    let mut others = bundle.others.len();
    let mut variables = 0;
    for tree in &bundle.collections {
        tree.visit(&mut |node| match node.doc.as_ref() {
            Doc::Request(doc) => add(doc),
            Doc::Folder(_) => folders += 1,
            Doc::Collection(doc) => variables += doc.variables.len(),
            Doc::Environment(_) | Doc::Dataset(_) | Doc::Mock(_) => {}
            Doc::WebSocket(_) | Doc::Grpc(_) => others += 1,
        });
    }
    counts.requests += others;
    counts.folders = folders;
    counts.variables += variables;
    counts
}

fn collection(tree: &Tree, files: &Workspace) -> FoundCollection {
    let mut room = OUTLINE;
    let outline = outline(&tree.children, &mut room);
    let mut total = 0;
    tree.visit(&mut |_| total += 1);
    FoundCollection {
        name: tree.doc.name().to_owned(),
        clash: same_collection(tree, files).map(|id| clash(id, files)),
        outline,
        more: total - 1 - (OUTLINE - room),
    }
}

fn outline(trees: &[Tree], room: &mut usize) -> Vec<OutlineNode> {
    let mut nodes = vec![];
    for tree in trees {
        if *room == 0 {
            break;
        }
        *room -= 1;
        nodes.push(match tree.doc.as_ref() {
            Doc::Request(doc) => request(doc),
            doc => other(doc, outline(&tree.children, room)),
        });
    }
    nodes
}

fn other(doc: &Doc, children: Vec<OutlineNode>) -> OutlineNode {
    OutlineNode {
        kind: doc.kind(),
        name: doc.name().to_owned(),
        method: None,
        children,
    }
}

fn request(doc: &RequestDoc) -> OutlineNode {
    OutlineNode {
        kind: Kind::Request,
        name: doc.name.clone(),
        method: Some(doc.method.clone()),
        children: vec![],
    }
}

fn clash(id: String, files: &Workspace) -> Clash {
    let name = files.get(&id).map(|entry| entry.doc.name().to_owned());
    Clash {
        id,
        name: name.unwrap_or_default(),
    }
}

/// Collection đang có trong workspace mà bản nhập là một phiên bản khác của nó.
pub(super) fn same_collection(tree: &Tree, files: &Workspace) -> Option<String> {
    let entry = files.get(&tree.id).ok()?;
    (entry.kind == Kind::Collection).then(|| entry.id.clone())
}

/// Môi trường ít khi có ID, nên cùng tên cũng coi là cùng một môi trường. `name` là tên nó sẽ mang trong
/// workspace.
pub(super) fn same_environment(
    doc: &EnvironmentDoc,
    name: &str,
    files: &Workspace,
) -> Option<String> {
    let is_same_id = |id: &&String| Some(id.as_str()) == old_id(doc);
    let is_same_name = |id: &&String| {
        files
            .get(id)
            .is_ok_and(|entry| entry.doc.name() == name && entry.problem.is_none())
    };
    let known = files.environments();
    known
        .iter()
        .find(is_same_id)
        .or_else(|| known.iter().find(is_same_name))
        .cloned()
}

pub(super) fn old_id(doc: &EnvironmentDoc) -> Option<&str> {
    doc.extra
        .get(ENVIRONMENT_ID)?
        .as_str()
        .filter(|id| !id.is_empty())
}

pub(super) fn globals(files: &Workspace) -> Vec<VariableDoc> {
    match files.get(GLOBALS).map(|entry| entry.doc.as_ref()) {
        Ok(Doc::Environment(doc)) => doc.variables.clone(),
        _ => vec![],
    }
}
