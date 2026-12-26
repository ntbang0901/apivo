use s1post_store::{BodyKind, Doc, Tree};
use serde_json::json;

use crate::{collection::tests::import_with, testing::Folder};

const WADL: &str = include_str!("../../tests/fixtures/wadl/sach.wadl");
const XSD: &str = include_str!("../../tests/fixtures/wadl/sach.xsd");

fn folder() -> Folder {
    Folder::new(&[("sach.wadl", WADL), ("sach.xsd", XSD)])
}

fn names(tree: &Tree) -> Vec<String> {
    tree.children
        .iter()
        .flat_map(|child| match child.doc.as_ref() {
            Doc::Request(doc) => vec![doc.name.clone()],
            doc => {
                let inside = names(child);
                inside
                    .into_iter()
                    .map(|name| format!("{}/{name}", doc.name()))
                    .collect()
            }
        })
        .collect()
}

#[test]
fn nested_resources_become_folders_and_methods_requests() {
    let bundle = import_with(&folder(), "sach.wadl", json!({}));
    let collection = &bundle.collections[0];
    assert_eq!(collection.doc.name(), "Thư viện 📚");
    assert_eq!(
        names(collection),
        ["books/timSach", "books/Thêm sách", "books/xoa", "dangNhap"]
    );
}

#[test]
fn parameters_headers_bodies_and_responses_are_kept() {
    let bundle = import_with(&folder(), "sach.wadl", json!({}));
    let books = &bundle.collections[0].children[0];
    let request = |index: usize| match books.children[index].doc.as_ref() {
        Doc::Request(doc) => doc.clone(),
        other => panic!("{other:?}"),
    };
    let search = request(0);
    assert_eq!(search.url, "{{baseUrl}}/v1/books");
    let params: Vec<(&str, &str, bool)> = search
        .params
        .iter()
        .map(|one| {
            (
                one.name.as_str(),
                one.value.as_deref().unwrap(),
                one.enabled,
            )
        })
        .collect();
    assert_eq!(
        params,
        [
            ("q", "string", false),
            ("size", "10", true),
            ("sort", "ten", true)
        ]
    );
    let headers: Vec<&str> = search.headers.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(headers, ["Accept", "X-Kho"]);
    assert!(search.params[2].description.contains("ten, nam"));
    let example = &search.examples[0].response;
    assert!(
        example.body.contains("<s:book xmlns:s=\"urn:sach\">"),
        "{}",
        example.body
    );
    let add = request(1);
    assert_eq!(add.body.kind, BodyKind::Xml);
    assert!(
        add.body.text.contains("<s:title>string</s:title>"),
        "{}",
        add.body.text
    );
}

#[test]
fn template_segments_and_forms() {
    let bundle = import_with(&folder(), "sach.wadl", json!({ "optionalParams": true }));
    let collection = &bundle.collections[0];
    let Doc::Request(delete) = collection.children[0].children[2].doc.as_ref() else {
        panic!("phải là request");
    };
    assert_eq!(delete.method, "DELETE");
    assert_eq!(delete.url, "{{baseUrl}}/v1/books/:id");
    assert_eq!(delete.path_params[0].value.as_deref(), Some("1"));
    let Doc::Request(login) = collection.children[1].doc.as_ref() else {
        panic!("phải là request");
    };
    assert_eq!(login.body.kind, BodyKind::Form);
    assert_eq!(login.body.form[1].name, "mật khẩu");
    assert!(login.body.form[1].enabled);
}
