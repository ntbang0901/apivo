//! Workspace thật trên đĩa cho các test lệnh quản lý.
#![allow(dead_code)]

use s1post_store::{Doc, EnvironmentDoc, Place, VariableDoc, Workspace};

use crate::support::Place as Dir;

pub const TOP: Place = Place {
    parent: None,
    index: None,
};

/// Workspace `w` trong thư mục của test.
pub fn workspace(dir: &Dir) -> Workspace {
    Workspace::create(dir.path("w"), "Cửa hàng 🛒").unwrap()
}

pub fn environment(files: &mut Workspace, name: &str, variables: Vec<VariableDoc>) -> String {
    let doc = EnvironmentDoc {
        name: name.to_owned(),
        variables,
        ..EnvironmentDoc::default()
    };
    files.add(Doc::Environment(doc), &TOP).unwrap()
}

/// Mọi file của workspace ghép lại, để tìm thứ không được phép nằm trong đó.
pub fn everything(dir: &Dir) -> String {
    let mut all = String::new();
    let mut waiting = vec![dir.path("w")];
    while let Some(folder) = waiting.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                waiting.push(path);
            } else {
                all += &String::from_utf8_lossy(&std::fs::read(&path).unwrap());
            }
        }
    }
    all
}
