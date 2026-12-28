mod access;
mod bodies;
mod params;
mod places;

use s1post_exchange::{Bundle, Chosen, Source};
use s1post_store::{BodyKind, CollectionDoc, Doc, Field, FolderDoc, RequestDoc, Tree};
use serde_json::{Map, Value, json};

use crate::testing::Folder;

/// Import file `main` of a folder with the given options.
pub fn import_with(folder: &Folder, main: &str, options: Value) -> Bundle {
    let source = Source {
        name: main,
        bytes: folder.bytes(main),
    };
    let format = crate::formats()
        .iter()
        .find(|one| one.recognizes(&source))
        .unwrap();
    let values: Map<String, Value> = options.as_object().cloned().unwrap_or_default();
    format
        .read(&source, &Chosen::new(format.options(), &values), folder)
        .unwrap()
}

/// Import the `paths` section of an OpenAPI 3.0 spec.
fn import_paths(paths: Value) -> Bundle {
    import_json(json!({ "openapi": "3.0.3", "paths": paths }), json!({}))
}

fn import_json(document: Value, options: Value) -> Bundle {
    let text = document.to_string();
    import_with(&Folder::new(&[("a.json", &text)]), "a.json", options)
}

fn import(text: &str) -> Bundle {
    import_with(&Folder::new(&[("a.yaml", text)]), "a.yaml", json!({}))
}

pub fn collection(bundle: &Bundle) -> &CollectionDoc {
    match bundle.collections[0].doc.as_ref() {
        Doc::Collection(doc) => doc,
        _ => panic!("expected a collection"),
    }
}

pub fn requests(bundle: &Bundle) -> Vec<&RequestDoc> {
    fn walk<'t>(tree: &'t Tree, found: &mut Vec<&'t RequestDoc>) {
        if let Doc::Request(doc) = tree.doc.as_ref() {
            found.push(doc);
        }
        tree.children.iter().for_each(|child| walk(child, found));
    }
    let mut found = vec![];
    walk(&bundle.collections[0], &mut found);
    found
}

/// Compact tree: `Folder[Request, Request]`.
pub fn outline(trees: &[Tree]) -> String {
    let one = |tree: &Tree| match tree.doc.as_ref() {
        Doc::Folder(FolderDoc { name, .. }) => format!("{name}[{}]", outline(&tree.children)),
        doc => doc.name().to_owned(),
    };
    trees.iter().map(one).collect::<Vec<_>>().join(", ")
}

pub fn rows(fields: &[Field]) -> Vec<String> {
    let one = |field: &Field| {
        let off = if field.enabled { "" } else { " (off)" };
        format!(
            "{}={}{off}",
            field.name,
            field.value.as_deref().unwrap_or("∅")
        )
    };
    fields.iter().map(one).collect()
}

pub fn notes(bundle: &Bundle) -> Vec<String> {
    let one = |note: &s1post_exchange::Note| format!("{}: {}", note.place, note.text);
    bundle.notes.iter().map(one).collect()
}

#[test]
fn a_small_api_becomes_a_collection_ready_to_send() {
    let bundle = import(
        "openapi: 3.0.3\n\
         info: {title: Cửa hàng 🐱, version: 1.0.10, description: Mua thú, contact: {email: a@b.vn}}\n\
         servers: [{url: 'https://api.vn/v1/'}]\n\
         tags: [{name: thú, description: Mèo và chó}]\n\
         components: {securitySchemes: {khóa: {type: http, scheme: bearer}}}\n\
         security: [{khóa: []}]\n\
         paths:\n\
         \x20 /pets/{petId}:\n\
         \x20   parameters: [{name: petId, in: path, required: true, schema: {type: integer, minimum: 5}}]\n\
         \x20   post:\n\
         \x20     tags: [thú]\n      summary: Sửa thú\n      deprecated: true\n\
         \x20     parameters:\n\
         \x20       - {name: dry, in: query, description: Chạy thử, schema: {type: boolean}}\n\
         \x20       - {name: X-Id, in: header, required: true, example: abc, schema: {type: string}}\n\
         \x20     requestBody: {content: {application/json: {schema: {type: object, properties: \
         {id: {type: integer, readOnly: true}, name: {type: string, example: Mèo}}}}}}\n\
         \x20     responses:\n\
         \x20       '200': {description: Xong, content: {application/json: {example: {id: 9}}}}\n\
         \x20       '404': {description: ''}\n",
    );
    assert_eq!(
        outline(&bundle.collections[0].children),
        "thú[Sửa thú (deprecated)]"
    );
    let doc = collection(&bundle);
    assert_eq!(doc.name, "Cửa hàng 🐱");
    assert_eq!(
        doc.description,
        "Mua thú\n\nv1.0.10 · [a@b.vn](<mailto:a@b.vn>)"
    );
    let auth = doc.auth.as_ref().unwrap();
    assert_eq!(
        (auth.kind.as_str(), &auth.params["token"]),
        ("bearer", &json!("{{token}}"))
    );
    assert_eq!(doc.variables[0].value, Some(json!("https://api.vn/v1")));
    let token = doc
        .variables
        .iter()
        .find(|one| one.name == "token")
        .unwrap();
    assert!(token.secret && token.value.is_none());

    let request = requests(&bundle)[0];
    assert_eq!(
        (request.method.as_str(), request.url.as_str()),
        ("POST", "{{baseUrl}}/pets/:petId")
    );
    assert_eq!(rows(&request.path_params), ["petId=5"]);
    assert_eq!(rows(&request.params), ["dry=true (off)"]);
    assert_eq!(request.params[0].description, "Chạy thử");
    assert_eq!(
        rows(&request.headers),
        ["Accept=application/json", "X-Id=abc"]
    );
    assert_eq!(request.auth, None);
    assert_eq!(request.body.kind, BodyKind::Json);
    assert_eq!(request.body.text, "{\n  \"name\": \"Mèo\"\n}");
    let examples: Vec<_> = request
        .examples
        .iter()
        .map(|one| {
            (
                one.name.as_str(),
                one.response.status,
                one.response.body.as_str(),
            )
        })
        .collect();
    assert_eq!(
        examples,
        [("Xong", 200, "{\n  \"id\": 9\n}"), ("Not Found", 404, "")]
    );
    assert_eq!(notes(&bundle), [""; 0]);
}

#[test]
fn examples_beyond_the_limit_are_counted() {
    let responses: Map<String, Value> = (200..235)
        .map(|status| (status.to_string(), json!({ "description": "x" })))
        .collect();
    let bundle = import_paths(json!({ "/a": { "get": { "responses": responses } } }));
    assert_eq!(requests(&bundle).len(), 1);
    let found = notes(&bundle);
    assert!(
        found
            .iter()
            .any(|note| note == "/a: Kept only the first 30 examples, 5 dropped"),
        "{found:?}"
    );
}

#[test]
fn notes_beyond_the_limit_are_counted_apart() {
    let paths: Map<String, Value> = (0..250)
        .map(|number| {
            let schema = json!({ "$ref": format!("#/thiếu{number}") });
            let content = json!({ "application/json": { "schema": schema } });
            let operation = json!({ "get": { "requestBody": { "content": content } } });
            (format!("/a{number}"), operation)
        })
        .collect();
    let servers = json!([{ "url": "https://a.vn" }]);
    let document = json!({ "openapi": "3.0.3", "servers": servers, "paths": paths });
    let bundle = import_json(document, json!({}));
    assert_eq!(bundle.notes.len(), 200);
    assert_eq!(bundle.unlisted, 50);
}
