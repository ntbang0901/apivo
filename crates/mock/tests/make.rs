//! The generated code runs and answers as the specification says.

mod support;

use s1post_exchange::Alone;
use s1post_mock::{
    Fetched, Freshness, Live, Made, Origin, PortChoice, apply_made, collection_operations,
    freshness, from_source, make, source_path, stored_path, table,
};
use s1post_spec::{ApiOperation, operations};
use s1post_store::{
    AuthDoc, BodyDoc, BodyKind, MockAnswers, MockDoc, MockFrom, MockHelper, MockMode,
    MockSourceKind, RequestDoc,
};
use serde_json::{Value, json};
use support::{Shop, example, request, send, start};

const JSON: [(&str, &str); 1] = [("Content-Type", "application/json")];
const KEY: [(&str, &str); 2] = [("Content-Type", "application/json"), ("X-Api-Key", "thu")];

struct Running {
    live: Live,
    /// Code `require`s files next to the mock at run time, so the folder has to stay.
    _shop: Shop,
}

impl std::ops::Deref for Running {
    type Target = Live;

    fn deref(&self) -> &Live {
        &self.live
    }
}

async fn run(made: &Made) -> Running {
    let mut shop = Shop::new(vec![]);
    shop.set(|mock| {
        mock.answers = MockAnswers::Code;
        mock.scenarios[0].code = Some(made.main.clone());
        mock.helpers = Some(vec![MockHelper {
            name: "rest".into(),
            code: made.rest.clone(),
        }]);
    });
    let live = start(shop.plan(), PortChoice::Any).await.0;
    Running { live, _shop: shop }
}

async fn call(live: &Live, line: &str, headers: &[(&str, &str)], body: &str) -> (u16, Value) {
    let answer = send(live.port(), line, headers, body).await;
    let status = answer
        .split(' ')
        .nth(1)
        .and_then(|one| one.parse().ok())
        .unwrap_or(0);
    let body = answer.split_once("\r\n\r\n").map_or("", |(_, body)| body);
    let value = serde_json::from_str(body).unwrap_or_else(|_| body.into());
    (status, value)
}

/// Another mock that uses ajv to check a value against a schema.
async fn checker() -> Running {
    let code = "const Ajv = require('ajv');
module.exports = (req) => {
  const ajv = new Ajv({ allErrors: true, unknownFormats: 'ignore' });
  return { body: ajv.validate(req.body.schema, req.body.value) ? 'ok' : ajv.errorsText() };
};";
    run(&Made {
        name: String::new(),
        main: code.into(),
        rest: String::new(),
    })
    .await
}

async fn fits(
    checker: &Live,
    operations: &[ApiOperation],
    method: &str,
    path: &str,
    got: &(u16, Value),
) {
    let operation = operations
        .iter()
        .find(|one| one.method == method && one.path == path)
        .unwrap();
    let reply = operation.replies.iter().find(|one| one.status == got.0);
    let schema = reply.and_then(|one| one.schema.as_ref());
    let schema = schema.unwrap_or_else(|| {
        panic!(
            "{method} {path} does not declare status {} with {}",
            got.0, got.1
        )
    });
    let asked = json!({ "schema": schema, "value": got.1 }).to_string();
    let (_, said) = call(checker, "POST /", &JSON, &asked).await;
    assert_eq!(said, "ok", "{method} {path} {}", got.1);
}

const SHOP: &str = r##"{
  "openapi": "3.0.3",
  "info": { "title": "Cửa hàng", "version": "1" },
  "components": {
    "securitySchemes": { "key": { "type": "apiKey", "name": "X-Api-Key", "in": "header" } },
    "schemas": {
      "Order": {
        "type": "object",
        "required": ["id", "customerName", "email", "total", "status", "createdAt"],
        "properties": {
          "id": { "type": "integer", "readOnly": true },
          "customerName": { "type": "string" },
          "email": { "type": "string", "format": "email" },
          "total": { "type": "number", "minimum": 0 },
          "quantity": { "type": "integer" },
          "status": { "type": "string", "enum": ["new", "paid"] },
          "createdAt": { "type": "string", "format": "date-time", "readOnly": true },
          "payment": { "oneOf": [
            { "type": "object", "required": ["card"], "properties": { "card": { "type": "string" } }, "additionalProperties": false },
            { "type": "object", "required": ["cash"], "properties": { "cash": { "type": "boolean" } }, "additionalProperties": false }
          ] }
        }
      },
      "Node": {
        "type": "object",
        "required": ["name"],
        "properties": {
          "name": { "type": "string" },
          "children": { "type": "array", "items": { "$ref": "#/components/schemas/Node" } }
        }
      }
    }
  },
  "paths": {
    "/orders": {
      "get": { "security": [{ "key": [] }], "responses": { "200": { "description": "", "content": { "application/json": { "schema": {
        "type": "object", "required": ["data", "total"],
        "properties": { "data": { "type": "array", "items": { "$ref": "#/components/schemas/Order" } }, "total": { "type": "integer" } }
      } } } } } },
      "post": {
        "security": [{ "key": [] }],
        "requestBody": { "content": { "application/json": { "schema": {
          "allOf": [{ "$ref": "#/components/schemas/Order" }], "required": ["customerName", "email", "total"]
        } } } },
        "responses": {
          "201": { "description": "", "content": { "application/json": { "schema": { "$ref": "#/components/schemas/Order" } } } },
          "422": { "description": "" }
        }
      }
    },
    "/orders/{orderId}": {
      "get": { "responses": { "200": { "description": "", "content": { "application/json": { "schema": { "$ref": "#/components/schemas/Order" } } } } } },
      "put": { "requestBody": { "content": { "application/json": { "schema": { "$ref": "#/components/schemas/Order" } } } },
               "responses": { "200": { "description": "", "content": { "application/json": { "schema": { "$ref": "#/components/schemas/Order" } } } } } },
      "patch": { "requestBody": { "content": { "application/json": { "schema": { "$ref": "#/components/schemas/Order" } } } },
                 "responses": { "200": { "description": "", "content": { "application/json": { "schema": { "$ref": "#/components/schemas/Order" } } } } } },
      "delete": { "responses": { "204": { "description": "" } } }
    },
    "/tree": {
      "get": { "responses": { "200": { "description": "", "content": { "application/json": { "schema": { "$ref": "#/components/schemas/Node" } } } } } }
    }
  }
}"##;

#[tokio::test(flavor = "multi_thread")]
async fn a_stateful_mock_from_openapi_creates_reads_updates_and_deletes() {
    let described = operations(SHOP.as_bytes(), &Alone).unwrap();
    let ops = described.operations;
    let made = make(
        &described.title,
        Origin::Operations(&ops),
        MockMode::Stateful,
    );
    assert!(
        made.main.contains("// @endpoint GET /orders/:orderId\n"),
        "{}",
        made.main
    );
    let live = run(&made).await;
    let checker = checker().await;

    let listed = call(&live, "GET /orders", &KEY, "").await;
    fits(&checker, &ops, "GET", "/orders", &listed).await;
    let seeded = listed.1["data"].as_array().unwrap().len();
    assert_eq!(listed.1["total"], seeded, "{}", made.main);
    assert_eq!(call(&live, "GET /orders", &JSON, "").await.0, 401);

    let refused = call(
        &live,
        "POST /orders",
        &KEY,
        r#"{"email":"a@b.co","total":-1}"#,
    )
    .await;
    assert_eq!(refused.0, 422, "{}", refused.1);
    let message = refused.1["error"]["message"].as_str().unwrap();
    assert!(message.contains("customerName is required"), "{message}");
    assert!(message.contains("total should be >= 0"), "{message}");
    let both =
        r#"{"customerName":"An","email":"a@b.co","total":1,"payment":{"card":"x","cash":true}}"#;
    assert_eq!(call(&live, "POST /orders", &KEY, both).await.0, 422);
    assert_eq!(call(&live, "POST /orders", &KEY, "{hỏng").await.0, 422);

    let sent = r#"{"customerName":"An","email":"a@b.co","total":12.5,"status":"new","payment":{"cash":true}}"#;
    let created = call(&live, "POST /orders", &KEY, sent).await;
    assert_eq!(created.0, 201, "{}", created.1);
    fits(&checker, &ops, "POST", "/orders", &created).await;
    let id = &created.1["id"];
    let one = call(&live, &format!("GET /orders/{id}"), &JSON, "").await;
    assert_eq!(one.1, created.1);
    assert_eq!(
        call(&live, "GET /orders", &KEY, "").await.1["total"],
        seeded + 1
    );
    let filtered = call(&live, "GET /orders?customerName=An&limit=5", &KEY, "").await;
    assert_eq!(filtered.1["total"], 1, "{}", filtered.1);
    let second = call(&live, "GET /orders?limit=2&page=2", &KEY, "").await;
    assert_eq!(second.1["data"][0]["id"], 3, "{}", second.1);

    let patched = call(
        &live,
        &format!("PATCH /orders/{id}"),
        &JSON,
        r#"{"status":"paid"}"#,
    )
    .await;
    fits(&checker, &ops, "PATCH", "/orders/:orderId", &patched).await;
    assert_eq!(
        (&patched.1["status"], &patched.1["total"]),
        (&json!("paid"), &json!(12.5))
    );
    let whole = r#"{"customerName":"Bình","email":"b@b.co","total":1,"status":"new"}"#;
    let replaced = call(&live, &format!("PUT /orders/{id}"), &JSON, whole).await;
    fits(&checker, &ops, "PUT", "/orders/:orderId", &replaced).await;
    assert_eq!(replaced.1["payment"], Value::Null);
    assert_eq!(replaced.1["createdAt"], created.1["createdAt"]);

    assert_eq!(
        call(&live, &format!("DELETE /orders/{id}"), &JSON, "")
            .await
            .0,
        204
    );
    assert_eq!(
        call(&live, &format!("GET /orders/{id}"), &JSON, "").await.0,
        404
    );
    assert_eq!(call(&live, "DELETE /orders/1", &JSON, "").await.0, 204);
    assert_eq!(call(&live, "POST /__mock/reset", &JSON, "").await.0, 200);
    let again = call(&live, "GET /orders", &KEY, "").await;
    assert_eq!(again.1["total"], seeded);
    assert_eq!(again.1["data"][0]["id"], 1);

    let tree = call(&live, "GET /tree", &JSON, "").await;
    fits(&checker, &ops, "GET", "/tree", &tree).await;
    live.live.stop().await;
    checker.live.stop().await;
}

const NEWER: &str = r##"
openapi: 3.1.0
info: { title: Kho, version: "1" }
components:
  schemas:
    Item:
      type: object
      required: [sku, tags]
      properties:
        sku: { type: string, pattern: "^[A-Z]{3}$" }
        note: { type: [string, "null"] }
        tags: { type: array, items: { type: string }, minItems: 1 }
        owner:
          anyOf:
            - { type: object, required: [email], properties: { email: { type: string, format: email } } }
            - { type: "null" }
        size:
          $ref: "#/components/schemas/Size"
          description: cỡ
    Size:
      allOf:
        - { type: object, required: [w], properties: { w: { type: integer, exclusiveMinimum: 0 } } }
        - { type: object, properties: { h: { type: integer } } }
paths:
  /items:
    get:
      responses:
        "200": { description: "", content: { application/json: { schema: { type: array, items: { $ref: "#/components/schemas/Item" } } } } }
    post:
      requestBody: { content: { application/json: { schema: { $ref: "#/components/schemas/Item" } } } }
      responses:
        "200": { description: "", content: { application/json: { schema: { $ref: "#/components/schemas/Item" } } } }
  /items/{sku}:
    get:
      responses:
        "200": { description: "", content: { application/json: { schema: { $ref: "#/components/schemas/Item" } } } }
  /health:
    get:
      responses:
        default: { description: "", content: { application/json: { schema: { oneOf: [{ type: object, required: [ok], properties: { ok: { type: boolean } } }, { type: string }] } } } }
  /export:
    get:
      responses:
        "200": { description: "", content: { text/csv: { example: "a,b\n1,2\n" } } }
"##;

#[tokio::test(flavor = "multi_thread")]
async fn every_answer_of_both_modes_fits_its_schema() {
    let described = operations(NEWER.as_bytes(), &Alone).unwrap();
    let ops = described.operations;
    let checker = checker().await;
    for mode in [MockMode::Static, MockMode::Stateful] {
        let made = make(&described.title, Origin::Operations(&ops), mode);
        let live = run(&made).await;
        for (line, method, path) in [
            ("GET /items", "GET", "/items"),
            ("GET /health", "GET", "/health"),
            ("GET /items/ABC", "GET", "/items/:sku"),
        ] {
            let got = call(&live, line, &JSON, "").await;
            // A mock with data only has the seeded records.
            if got.0 != 404 {
                fits(&checker, &ops, method, path, &got).await;
            }
        }
        if mode == MockMode::Stateful {
            let sent = r#"{"sku":"XYZ","tags":["a"]}"#;
            let created = call(&live, "POST /items", &JSON, sent).await;
            assert_eq!(created.1["sku"], "XYZ", "{}", made.main);
            fits(&checker, &ops, "POST", "/items", &created).await;
            assert_eq!(call(&live, "GET /items/XYZ", &JSON, "").await.1, created.1);
            assert_eq!(call(&live, "POST /items", &JSON, sent).await.0, 409);
        }
        let csv = call(&live, "GET /export", &JSON, "").await;
        assert_eq!(csv.1, "a,b\n1,2\n", "{}", made.main);
        live.live.stop().await;
    }
    checker.live.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_is_accepted_under_the_name_the_source_gives_it() {
    let spec = r#"{ "openapi": "3.0.3", "info": { "title": "Kho", "version": "1" },
      "components": { "securitySchemes": {
        "header": { "type": "apiKey", "name": "X-Khoa", "in": "header" },
        "query": { "type": "apiKey", "name": "k", "in": "query" } } },
      "security": [{ "header": [] }, { "query": [] }],
      "paths": { "/a": { "get": { "responses": { "200": { "description": "" } } } } } }"#;
    let ops = operations(spec.as_bytes(), &Alone).unwrap().operations;
    let made = make("Kho", Origin::Operations(&ops), MockMode::Stateful);
    let live = run(&made).await;
    assert_eq!(call(&live, "GET /a", &[], "").await.0, 401);
    assert_eq!(call(&live, "GET /a?khac=1", &[], "").await.0, 401);
    // Looks like a login but is not.
    assert_eq!(call(&live, "GET /a?author=An", &[], "").await.0, 401);
    let own = [("Postman-Token", "1")];
    assert_eq!(call(&live, "GET /a", &own, "").await.0, 401);
    let bearer = [("Authorization", "Bearer 1")];
    assert_eq!(call(&live, "GET /a", &bearer, "").await.0, 200);
    assert_eq!(call(&live, "GET /a", &[("x-khoa", "1")], "").await.0, 200);
    assert_eq!(call(&live, "GET /a?k=1", &[], "").await.0, 200);
    live.live.stop().await;

    let mut private = request("GET", "{{baseUrl}}/rieng", vec![]);
    let params = serde_json::from_value(json!({ "key": "X-Khoa", "value": "{{khoa}}" })).unwrap();
    private.auth = Some(AuthDoc {
        kind: "apikey".into(),
        params,
    });
    let shop = Shop::new(vec![private]);
    let ops = collection_operations(&shop.workspace, &shop.collection);
    let made = make("kho", Origin::Operations(&ops), MockMode::Stateful);
    let live = run(&made).await;
    assert_eq!(call(&live, "GET /rieng", &[], "").await.0, 401);
    assert_eq!(
        call(&live, "GET /rieng", &[("X-Khoa", "1")], "").await.0,
        200
    );
    live.live.stop().await;
}

fn with_body(mut request: RequestDoc, text: &str) -> RequestDoc {
    request.body = BodyDoc {
        kind: BodyKind::Json,
        text: text.into(),
        ..BodyDoc::default()
    };
    request
}

#[tokio::test(flavor = "multi_thread")]
async fn a_collection_becomes_a_mock_with_its_saved_examples_as_seed() {
    let books = r#"{"items":[{"id":7,"title":"Dế Mèn","price":5}],"total":1}"#;
    let shop = Shop::new(vec![
        request(
            "GET",
            "{{baseUrl}}/books",
            vec![example("tất cả", 200, books)],
        ),
        with_body(
            request("POST", "{{baseUrl}}/books", vec![]),
            r#"{"title":"Mới","price":1}"#,
        ),
        request("GET", "{{baseUrl}}/books/7", vec![]),
        request("DELETE", "{{baseUrl}}/books/:bookId", vec![]),
        request(
            "GET",
            "https://api.example.com/version",
            vec![example("v", 200, r#"{"v":"2"}"#)],
        ),
    ]);
    let ops = collection_operations(&shop.workspace, &shop.collection);
    let made = make(
        "collection “Cửa hàng”",
        Origin::Operations(&ops),
        MockMode::Stateful,
    );
    let live = run(&made).await;
    let listed = call(&live, "GET /books", &JSON, "").await;
    assert_eq!(
        listed.1,
        serde_json::from_str::<Value>(books).unwrap(),
        "{}",
        made.main
    );
    let refused = call(&live, "POST /books", &JSON, "{}").await;
    assert_eq!(refused.0, 400);
    assert!(
        refused.1["error"]["message"]
            .as_str()
            .unwrap()
            .contains("title")
    );
    let created = call(
        &live,
        "POST /books",
        &JSON,
        r#"{"title":"Đất rừng","price":9}"#,
    )
    .await;
    assert_eq!(
        (created.0, &created.1["id"]),
        (201, &json!(8)),
        "{}",
        created.1
    );
    assert_eq!(
        call(&live, "GET /books/8", &JSON, "").await.1["title"],
        "Đất rừng"
    );
    assert_eq!(call(&live, "DELETE /books/8", &JSON, "").await.0, 204);
    assert_eq!(
        call(&live, "GET /version", &JSON, "").await.1,
        json!({ "v": "2" })
    );
    live.live.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn tables_and_the_cart_sample_run() {
    let csv = "id,Tên,giá\n1,Táo,10\n2,Lê,12\n";
    let tables = [
        table("sản phẩm", csv.as_bytes(), false).unwrap(),
        table("users", br#"{"users":[{"name":"An"}]}"#, true).unwrap(),
    ];
    let made = make("dữ liệu", Origin::Tables(&tables), MockMode::Static);
    let live = run(&made).await;
    let listed = call(
        &live,
        "GET /s%E1%BA%A3n-ph%E1%BA%A9m?T%C3%AAn=L%C3%AA",
        &JSON,
        "",
    )
    .await;
    assert_eq!(
        listed.1,
        json!([{ "id": "2", "Tên": "Lê", "giá": "12" }]),
        "{}",
        made.main
    );
    let count = async |line: &str| {
        call(&live, line, &JSON, "")
            .await
            .1
            .as_array()
            .unwrap()
            .len()
    };
    let base = "GET /s%E1%BA%A3n-ph%E1%BA%A9m";
    for (query, wanted) in [
        ("limit=-1", 2),
        ("limit=x", 2),
        ("limit=1", 1),
        ("page=-3", 2),
        ("offset=1", 1),
        ("page=9", 0),
    ] {
        assert_eq!(count(&format!("{base}?{query}")).await, wanted, "{query}");
    }
    let created = call(&live, "POST /users", &JSON, r#"{"name":"Bình"}"#).await;
    assert_eq!(created.1, json!({ "id": 2, "name": "Bình" }));
    assert_eq!(call(&live, "POST /users", &JSON, "[1]").await.0, 400);
    live.live.stop().await;
    assert!(table("x", b"{}", true).unwrap_err().contains("“x”"));
    assert!(table("x", b"a,b\n", false).is_err());

    let live = run(&make("mẫu", Origin::Cart, MockMode::Stateful)).await;
    assert_eq!(call(&live, "POST /checkout", &JSON, "").await.0, 409);
    let added = call(
        &live,
        "POST /cart/items",
        &JSON,
        r#"{"name":"Sách","price":3,"quantity":2}"#,
    )
    .await;
    assert_eq!(added.0, 201, "{}", added.1);
    assert_eq!(call(&live, "GET /cart", &JSON, "").await.1["total"], 6);
    assert_eq!(call(&live, "POST /checkout", &JSON, "").await.0, 200);
    assert_eq!(call(&live, "GET /cart", &JSON, "").await.1["total"], 0);
    live.live.stop().await;
}

fn never(_: &std::path::Path) -> bool {
    false
}

#[test]
fn a_changed_source_only_replaces_code_nobody_touched() {
    let shop = Shop::new(vec![]);
    let root = shop.workspace.root();
    let data = root.join("don.csv");
    std::fs::write(&data, "id,name\n1,Táo\n").unwrap();
    assert_eq!(stored_path(root, &data), "don.csv");
    assert_eq!(source_path(root, "don.csv"), root.join("don.csv"));
    let from = MockFrom {
        kind: MockSourceKind::Rows,
        source: "don.csv".into(),
        mode: MockMode::Stateful,
        sync: true,
        ..MockFrom::default()
    };
    let mut doc = MockDoc {
        from: Some(from.clone()),
        ..MockDoc::default()
    };
    let first = from_source(&shop.workspace, &from, &Fetched::Nothing, &never).unwrap();
    apply_made(&mut doc, &first);
    assert_eq!(freshness(&doc, &first), Freshness::Current);

    std::fs::write(&data, "id,name\n1,Lê\n").unwrap();
    let second = from_source(&shop.workspace, &from, &Fetched::Nothing, &never).unwrap();
    assert_eq!(freshness(&doc, &second), Freshness::Untouched);

    doc.helpers.as_mut().unwrap()[0]
        .code
        .push_str("// của tôi\n");
    assert_eq!(freshness(&doc, &second), Freshness::Edited);
    // Once the user brings it in line with the new version, there is nothing left to ask.
    doc.helpers.as_mut().unwrap()[0]
        .code
        .clone_from(&second.rest);
    doc.scenarios[0].code = Some(second.main.clone());
    assert_eq!(freshness(&doc, &second), Freshness::Current);

    std::fs::remove_file(&data).unwrap();
    assert!(
        from_source(&shop.workspace, &from, &Fetched::Nothing, &never)
            .unwrap_err()
            .contains("don.csv")
    );
}

#[test]
fn a_specification_never_pulls_in_files_outside_the_workspace() {
    let shop = Shop::new(vec![]);
    let root = shop.workspace.root();
    std::fs::write(
        root.parent().unwrap().join("rieng.yaml"),
        "type: string\nexample: kín\n",
    )
    .unwrap();
    std::fs::write(root.join("chung.yaml"), "type: string\nexample: chung\n").unwrap();
    std::fs::create_dir(root.join("api")).unwrap();
    let spec = "openapi: 3.0.0
info: { title: T, version: '1' }
paths:
  /a:
    get:
      responses:
        '200': { description: '', content: { application/json: { schema: { $ref: '../chung.yaml' } } } }
  /b:
    get:
      responses:
        '200': { description: '', content: { application/json: { schema: { $ref: '../../rieng.yaml' } } } }
";
    std::fs::write(root.join("api/spec.yaml"), spec).unwrap();
    let from = MockFrom {
        kind: MockSourceKind::Spec,
        source: "api/spec.yaml".into(),
        ..MockFrom::default()
    };
    let made = from_source(&shop.workspace, &from, &Fetched::Nothing, &never).unwrap();
    assert!(made.main.contains("chung"), "{}", made.main);
    assert!(!made.main.contains("kín"), "{}", made.main);
}
