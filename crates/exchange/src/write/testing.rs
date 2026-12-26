//! Dữ liệu dựng sẵn cho test của các định dạng ghi ra.

use std::sync::Arc;

use s1post_store::{AuthDoc, CollectionDoc, Doc, Field, FolderDoc, RequestDoc, Tree, WebSocketDoc};
use serde_json::{Map, Value};

use super::{Export, Output, Writer};
use crate::Chosen;

pub fn tree(id: &str, doc: Doc, children: Vec<Tree>) -> Tree {
    Tree {
        id: id.into(),
        doc: Arc::new(doc),
        children,
    }
}

pub fn collection(id: &str, doc: CollectionDoc, children: Vec<Tree>) -> Tree {
    tree(id, Doc::Collection(doc), children)
}

pub fn folder(id: &str, name: &str, children: Vec<Tree>) -> Tree {
    let doc = FolderDoc {
        name: name.into(),
        ..FolderDoc::default()
    };
    tree(id, Doc::Folder(doc), children)
}

pub fn request(id: &str, doc: RequestDoc) -> Tree {
    tree(id, Doc::Request(Box::new(doc)), vec![])
}

/// WebSocket dùng một mục trong két ở header.
pub fn socket(id: &str) -> Tree {
    let doc = WebSocketDoc {
        name: "Giá trực tiếp".into(),
        url: "wss://gia.vn/ws".into(),
        headers: vec![Field::new("Authorization", "Bearer {{vault:gia}}")],
        tags: vec!["thử".into()],
        ..WebSocketDoc::default()
    };
    tree(id, Doc::WebSocket(Box::new(doc)), vec![])
}

pub fn auth(kind: &str, params: &[(&str, &str)]) -> AuthDoc {
    let params: Map<String, Value> = params
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).into()))
        .collect();
    AuthDoc {
        kind: kind.into(),
        params,
    }
}

pub fn write(writer: &dyn Writer, export: &Export, options: Value) -> Output {
    let Value::Object(options) = options else {
        panic!("lựa chọn phải là object")
    };
    writer
        .write(export, &Chosen::new(writer.options(), &options))
        .unwrap()
}

pub fn text(output: &Output, path: &str) -> String {
    let file = output.files.iter().find(|file| file.path == path);
    let known: Vec<&str> = output.files.iter().map(|file| file.path.as_str()).collect();
    let file = file.unwrap_or_else(|| panic!("không có {path} trong {known:?}"));
    String::from_utf8(file.bytes.clone()).unwrap()
}
