//! Đồ dùng chung cho test của các định dạng.

use std::{
    collections::BTreeMap,
    io,
    sync::{Arc, Mutex},
};

use s1post_runner::{Event, FileAccess, Listener, RunOptions, Runner, RunnerConfig};
use s1post_script::TestStatus;
use s1post_store::{
    Doc, RequestDoc, SavedMessage, Tree, VariableDoc, WebSocketDoc, collection_to_model,
};
use s1post_testkit::Server;
use serde_json::{Map, Value};

use crate::{Beside, Bundle, Chosen, Format, Source, Unreadable, formats};

/// Mọi phần tử của mọi collection, kèm chỗ đứng kiểu `Collection / Folder / Request`.
pub(crate) fn outline(bundle: &Bundle) -> Vec<(String, &Doc)> {
    fn go<'a>(tree: &'a Tree, at: &str, found: &mut Vec<(String, &'a Doc)>) {
        let at = match at {
            "" => tree.doc.name().to_owned(),
            _ => format!("{at} / {}", tree.doc.name()),
        };
        found.push((at.clone(), tree.doc.as_ref()));
        tree.children.iter().for_each(|child| go(child, &at, found));
    }
    let mut found = vec![];
    bundle
        .collections
        .iter()
        .for_each(|tree| go(tree, "", &mut found));
    found
}

pub(crate) fn places(bundle: &Bundle) -> Vec<String> {
    outline(bundle).into_iter().map(|(at, _)| at).collect()
}

pub(crate) fn request<'a>(bundle: &'a Bundle, name: &str) -> &'a RequestDoc {
    let found = outline(bundle).into_iter().find_map(|(_, doc)| match doc {
        Doc::Request(request) if request.name == name => Some(request.as_ref()),
        _ => None,
    });
    found.unwrap_or_else(|| panic!("không có request {name}: {:?}", places(bundle)))
}

pub(crate) fn socket<'a>(bundle: &'a Bundle, name: &str) -> &'a WebSocketDoc {
    let found = outline(bundle).into_iter().find_map(|(_, doc)| match doc {
        Doc::WebSocket(socket) if socket.name == name => Some(socket.as_ref()),
        _ => None,
    });
    found.unwrap_or_else(|| panic!("không có WebSocket {name}: {:?}", places(bundle)))
}

/// Each saved message, as `name (type): content`.
pub(crate) fn saved_messages(socket: &WebSocketDoc) -> Vec<String> {
    let row = |one: &SavedMessage| format!("{} ({:?}): {}", one.name, one.kind, one.text);
    socket.messages.iter().map(row).collect()
}

pub(crate) fn request_auth(bundle: &Bundle, name: &str) -> Map<String, Value> {
    let auth = request(bundle, name).auth.as_ref();
    let params = &auth
        .unwrap_or_else(|| panic!("{name} không có xác thực"))
        .params;
    params
        .iter()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

/// Biến của collection đầu tiên, dạng `tên=giá trị`, biến bí mật có thêm `*`.
pub(crate) fn variables(variables: &[VariableDoc]) -> Vec<String> {
    let row = |one: &VariableDoc| {
        let value = match &one.value {
            Some(Value::String(text)) => text.clone(),
            Some(value) => value.to_string(),
            None => String::new(),
        };
        let mark = if one.secret { "*" } else { "" };
        format!("{}{mark}={value}", one.name)
    };
    variables.iter().map(row).collect()
}

pub(crate) fn collection_variables(bundle: &Bundle) -> Vec<String> {
    match bundle.collections[0].doc.as_ref() {
        Doc::Collection(doc) => variables(&doc.variables),
        _ => panic!("không phải collection"),
    }
}

/// Mọi thứ sẽ nằm trong file của workspace: giá trị của biến bí mật đã được cất đi chỗ khác.
pub(crate) fn written(bundle: &Bundle) -> String {
    let hide = |variables: &mut Vec<VariableDoc>| {
        for variable in variables.iter_mut().filter(|one| one.secret) {
            variable.value = None;
        }
    };
    let mut text = String::new();
    for (_, doc) in outline(bundle) {
        let mut doc = doc.clone();
        if let Doc::Collection(collection) = &mut doc {
            hide(&mut collection.variables);
        }
        text.push_str(&serde_json::to_string(&doc).unwrap());
    }
    for environment in &bundle.environments {
        let mut environment = environment.clone();
        hide(&mut environment.variables);
        text.push_str(&serde_json::to_string(&environment).unwrap());
    }
    text
}

#[derive(Default)]
struct Seen(Mutex<Vec<Event>>);

impl Listener for Seen {
    fn on(&self, event: &Event) {
        self.0.lock().unwrap().push(event.clone());
    }
}

/// Chạy collection đã nhập bằng engine, với môi trường đầu tiên và `__BASE__` là địa chỉ server thử.
/// Trả về tên các test, `+` đạt, `-` hỏng, cùng mọi lỗi của script.
pub(crate) async fn run(bundle: &Bundle, server: &Server) -> Vec<String> {
    let mut tree = bundle.collections[0].clone();
    let Doc::Collection(collection) = Arc::make_mut(&mut tree.doc) else {
        panic!("không phải collection")
    };
    for environment in bundle.environments.iter().take(1) {
        for variable in environment.variables.iter().filter(|one| one.enabled) {
            collection.variables.retain(|one| one.name != variable.name);
            collection.variables.push(variable.clone());
        }
    }
    for variable in &mut collection.variables {
        if variable.value == Some("__BASE__".into()) {
            variable.value = Some(server.url("").into());
        }
    }
    let seen = Arc::new(Seen::default());
    let runner = Runner::new(RunnerConfig::new(FileAccess::new("."))).unwrap();
    let collection = collection_to_model(&tree);
    let ran = runner.run(&collection, RunOptions::default(), seen.clone());
    ran.await.unwrap();
    let mut found = vec![];
    for event in seen.0.lock().unwrap().iter() {
        if let Event::ItemFinished(report) = event {
            for test in &report.tests {
                match &test.result.status {
                    TestStatus::Passed => found.push(format!("+{}", test.result.name)),
                    TestStatus::Failed(why) => {
                        found.push(format!("-{} {why:?}", test.result.name));
                    }
                    TestStatus::Skipped => {}
                }
            }
            found.extend(report.script_errors.iter().map(|one| format!("-{one:?}")));
        }
    }
    found
}

pub(crate) fn notes(bundle: &Bundle) -> Vec<String> {
    let line = |note: &crate::Note| format!("{}: {}", note.place, note.text);
    bundle.notes.iter().map(line).collect()
}

/// Các file nằm cạnh nhau trong bộ nhớ.
#[derive(Default)]
pub(crate) struct Files(BTreeMap<&'static str, &'static str>);

impl Files {
    pub fn new(files: &[(&'static str, &'static str)]) -> Self {
        Self(files.iter().copied().collect())
    }

    /// Đọc `path` như người dùng vừa chọn nó, với các file khác nằm bên cạnh.
    pub fn read(&self, name: &str, path: &str) -> Result<Bundle, Unreadable> {
        read_beside(name, self.0[path].as_bytes(), self)
    }
}

impl Beside for Files {
    fn read(&self, reference: &str) -> io::Result<Vec<u8>> {
        let text = self.0.get(reference).ok_or(io::ErrorKind::NotFound)?;
        Ok(text.as_bytes().to_vec())
    }

    fn list(&self) -> Vec<String> {
        self.0.keys().map(|path| (*path).to_owned()).collect()
    }
}

pub(crate) fn format_of(name: &str, bytes: &[u8]) -> Option<&'static str> {
    let source = Source { name, bytes };
    formats()
        .iter()
        .find(|format| format.recognizes(&source))
        .map(|format| format.id())
}

pub(crate) fn read_beside(
    name: &str,
    bytes: &[u8],
    beside: &dyn Beside,
) -> Result<Bundle, Unreadable> {
    let source = Source { name, bytes };
    let format: &dyn Format = *formats()
        .iter()
        .find(|format| format.recognizes(&source))
        .unwrap_or_else(|| panic!("không định dạng nào nhận {name:?}"));
    format.read(&source, &Chosen::new(format.options(), &Map::new()), beside)
}

pub(crate) fn read(name: &str, bytes: &[u8]) -> Result<Bundle, Unreadable> {
    read_beside(name, bytes, &crate::Alone)
}
