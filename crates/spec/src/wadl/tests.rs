use std::collections::HashSet;

use s1post_store::{BodyKind, Doc, Tree};
use serde_json::json;

use crate::{collection::tests::import_with, testing::Folder};

const WADL: &str = include_str!("../../tests/fixtures/wadl/books.wadl");
const XSD: &str = include_str!("../../tests/fixtures/wadl/books.xsd");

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
        panic!("expected a request");
    };
    assert_eq!(delete.method, "DELETE");
    assert_eq!(delete.url, "{{baseUrl}}/v1/books/:id");
    assert_eq!(delete.path_params[0].value.as_deref(), Some("1"));
    let Doc::Request(login) = collection.children[1].doc.as_ref() else {
        panic!("expected a request");
    };
    assert_eq!(login.body.kind, BodyKind::Form);
    assert_eq!(login.body.form[1].name, "mật khẩu");
    assert!(login.body.form[1].enabled);
}

/// A resource as Jersey generates it: regex in braces, several parameters in one segment, matrix parameters.
#[test]
fn unusual_paths_keep_every_parameter() {
    let text = r#"<application xmlns="http://wadl.dev.java.net/2009/02"><resources base="http://a.test/">
<resource path="don/{ma: [0-9]+}.json/{tu}-{den}">
<param name="ma" style="template" default="7"/><param name="tu" style="template" default="1"/>
<param name="phien" style="matrix" default="x1"/><param name="tuy_chon" style="matrix"/>
<method name="GET"/></resource></resources></application>"#;
    let bundle = import_with(&Folder::new(&[("a.wadl", text)]), "a.wadl", json!({}));
    let collection = &bundle.collections[0];
    let Doc::Request(doc) = collection.children[0].doc.as_ref() else {
        panic!("expected a request");
    };
    assert_eq!(doc.name, "GET /don/{ma}.json/{tu}-{den}");
    assert_eq!(doc.url, "{{baseUrl}}/don/:ma.json/{{tu}}-{{den}};phien=x1");
    assert_eq!(doc.path_params.len(), 1);
    assert_eq!(doc.path_params[0].value.as_deref(), Some("7"));
    let Doc::Collection(collection) = collection.doc.as_ref() else {
        panic!("expected a collection");
    };
    let variables: Vec<&str> = collection
        .variables
        .iter()
        .map(|one| one.name.as_str())
        .collect();
    assert_eq!(variables, ["baseUrl", "tu", "den"]);
    assert_eq!(collection.variables[1].value, Some("1".into()));
}

#[test]
fn credentials_in_the_base_address_become_secret_variables() {
    let text = r#"<application xmlns="http://wadl.dev.java.net/2009/02"><resources base="http://ann:Kín-1@a.test/v1?apiKey=k-91">
<resource path="don"><method name="GET"/></resource></resources></application>"#;
    let bundle = import_with(&Folder::new(&[("a.wadl", text)]), "a.wadl", json!({}));
    let collection = &bundle.collections[0];
    let Doc::Request(doc) = collection.children[0].doc.as_ref() else {
        panic!("expected a request");
    };
    assert_eq!(doc.url, "{{baseUrl}}/v1/don");
    assert_eq!(doc.params[0].value.as_deref(), Some("{{apiKey}}"));
    assert_eq!(
        doc.auth.as_ref().unwrap().params["password"],
        "{{password}}"
    );
    let Doc::Collection(collection) = collection.doc.as_ref() else {
        panic!("expected a collection");
    };
    let secrets = collection.variables.iter().filter(|one| one.secret);
    assert_eq!(secrets.count(), 2, "{:?}", collection.variables);
    assert!(!format!("{:?}", bundle.notes).contains("k-91"));
}

#[test]
fn resources_that_share_a_path_keep_their_own_ids() {
    let text = r#"<application xmlns="http://wadl.dev.java.net/2009/02">
<resources base="http://a.test/"><resource path="don"><method name="GET"/></resource><resource path="don"><method name="GET"/></resource></resources>
<resources base="http://b.test/"><resource path="don"><method name="GET"/></resource></resources></application>"#;
    let bundle = import_with(&Folder::new(&[("a.wadl", text)]), "a.wadl", json!({}));
    let ids: HashSet<&String> = bundle.collections[0]
        .children
        .iter()
        .map(|child| &child.id)
        .collect();
    assert_eq!(ids.len(), 3);
}
