//! Adds a new mock to the workspace, shared by the app and the command line.

use std::{fs, path::Path};

use s1post_exchange::PostmanMock;
use s1post_store::{
    Doc, Kind, MOCK_PORT, MockAnswers, MockDoc, MockFrom, Place, StoreError, Workspace,
};

use super::{Made, apply};
use crate::plan::Plan;

/// A name no mock uses yet.
pub fn free_mock_name(files: &Workspace, name: &str) -> String {
    let taken = |name: &str| {
        let mocks = files.mocks().iter().filter_map(|id| files.get(id).ok());
        mocks.into_iter().any(|entry| entry.doc.name() == name)
    };
    if !taken(name) {
        return name.to_owned();
    }
    (2..)
        .map(|number| format!("{name} {number}"))
        .find(|name| !taken(name))
        .unwrap_or_else(|| name.to_owned())
}

/// The first port no mock in the workspace uses.
pub fn free_mock_port(files: &Workspace) -> u16 {
    let used: Vec<u16> = files
        .mocks()
        .iter()
        .filter_map(|id| Plan::doc(files, id).ok())
        .map(|doc| doc.port)
        .collect();
    (MOCK_PORT..u16::MAX)
        .find(|port| !used.contains(port))
        .unwrap_or(MOCK_PORT)
}

/// A new code mock with an unused name and port, not yet written to the workspace.
pub fn new_code_mock(files: &Workspace, name: &str, environment: Option<String>) -> MockDoc {
    MockDoc {
        name: free_mock_name(files, name),
        port: free_mock_port(files),
        environment: environment.filter(|id| files.get(id).is_ok()),
        answers: MockAnswers::Code,
        ..MockDoc::default()
    }
}

/// Adds a mock with freshly generated code. With an empty `from` there is no source to stay in step with.
pub fn add_code_mock(
    files: &mut Workspace,
    made: &Made,
    from: Option<MockFrom>,
    environment: Option<String>,
) -> Result<String, StoreError> {
    let mut doc = new_code_mock(files, &made.name, environment);
    // Only a collection inside the workspace can give examples to `pm.mock`.
    doc.collection = from
        .as_ref()
        .map(|from| from.source.clone())
        .filter(|source| {
            let found = files.get(source);
            found.is_ok_and(|entry| entry.kind == Kind::Collection)
        });
    doc.from = from;
    apply(&mut doc, made);
    files.add(Doc::Mock(Box::new(doc)), &Place::default())
}

/// Adds a mock read from a Postman folder, with its data files. Returns the ID and what could not be converted.
pub fn add_postman(
    files: &mut Workspace,
    one: PostmanMock,
) -> Result<(String, Vec<String>), StoreError> {
    let mut doc = one.doc;
    doc.name = free_mock_name(files, &doc.name);
    let is_taken = files
        .mocks()
        .iter()
        .filter_map(|id| Plan::doc(files, id).ok())
        .any(|other| other.port == doc.port);
    if is_taken {
        doc.port = free_mock_port(files);
    }
    let name = doc.name.clone();
    let mut warnings: Vec<String> = one
        .warnings
        .into_iter()
        .map(|warning| format!("“{name}”: {warning}"))
        .collect();
    let id = files.add(Doc::Mock(Box::new(doc)), &Place::default())?;
    let home = files.get(&id)?.path.parent().map(Path::to_owned);
    for (file, bytes) in one.files {
        let Some(target) = home.as_ref().map(|home| home.join(&file)) else {
            continue;
        };
        let written = target
            .parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::write(&target, bytes));
        if written.is_err() {
            warnings.push(format!("“{name}”: could not copy `{}`", file.display()));
        }
    }
    Ok((id, warnings))
}
