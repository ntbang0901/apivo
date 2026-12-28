use s1post_store::{BodyKind, Doc, PartKind};
use s1post_testkit::{Reply, Server};
use serde_json::json;

use crate::testing::*;

// One file keeps a Vietnamese name ("Tải lên") on purpose: people do have collections with such names.
fn bru_folder() -> Files {
    Files::new(&[
        (
            "bruno.json",
            include_str!("../../tests/fixtures/bruno/shop/bruno.json"),
        ),
        (".env", include_str!("../../tests/fixtures/bruno/shop/.env")),
        (
            "collection.bru",
            include_str!("../../tests/fixtures/bruno/shop/collection.bru"),
        ),
        (
            "environments/Thu.bru",
            include_str!("../../tests/fixtures/bruno/shop/environments/Staging.bru"),
        ),
        (
            "Orders/folder.bru",
            include_str!("../../tests/fixtures/bruno/shop/Orders/folder.bru"),
        ),
        (
            "Orders/List orders.bru",
            include_str!("../../tests/fixtures/bruno/shop/Orders/List orders.bru"),
        ),
        (
            "Log in.bru",
            include_str!("../../tests/fixtures/bruno/shop/Log in.bru"),
        ),
        (
            "Stock query.bru",
            include_str!("../../tests/fixtures/bruno/shop/Stock query.bru"),
        ),
        (
            "Tải lên.bru",
            include_str!("../../tests/fixtures/bruno/shop/Tải lên.bru"),
        ),
        (
            "Broken.bru",
            include_str!("../../tests/fixtures/bruno/shop/Broken.bru"),
        ),
        (
            "Events.bru",
            include_str!("../../tests/fixtures/bruno/shop/Events.bru"),
        ),
    ])
}

fn open_folder() -> Files {
    Files::new(&[
        (
            "opencollection.yml",
            include_str!("../../tests/fixtures/bruno/open/opencollection.yml"),
        ),
        (
            "environments/Trial.yml",
            include_str!("../../tests/fixtures/bruno/open/environments/Trial.yml"),
        ),
        (
            "users/folder.yml",
            include_str!("../../tests/fixtures/bruno/open/users/folder.yml"),
        ),
        (
            "users/list.yml",
            include_str!("../../tests/fixtures/bruno/open/users/list.yml"),
        ),
    ])
}

#[test]
fn a_bru_folder_keeps_order_inheritance_and_disabled_lines() {
    let bundle = bru_folder().read("bruno.json", "bruno.json").unwrap();
    assert_eq!(
        places(&bundle),
        [
            "Warehouse",
            "Warehouse / Orders",
            "Warehouse / Orders / List orders",
            "Warehouse / Log in",
            "Warehouse / Stock query",
            "Warehouse / Tải lên",
        ]
    );
    assert_eq!(
        collection_variables(&bundle),
        [
            "region=vn",
            "API_SECRET*=bi-mat-trong-dot-env-41",
            "apiKey*=khoa-api-cua-kho-12",
        ]
    );
    let Doc::Collection(collection) = bundle.collections[0].doc.as_ref() else {
        panic!("expected a collection")
    };
    assert_eq!(
        collection.auth.as_ref().unwrap().params["token"],
        "{{token}}"
    );
    assert_eq!(collection.description, "Warehouse docs.");
    assert!(!collection.headers[1].enabled);
    assert_eq!(
        variables(&bundle.environments[0].variables),
        ["base_url=__BASE__", "old=1", "token*="]
    );
    assert!(!bundle.environments[0].variables[1].enabled);

    let list = request(&bundle, "List orders");
    assert_eq!(list.url, "{{base_url}}/orders/:shop");
    assert_eq!(list.path_params[0].value.as_deref(), Some("hn"));
    assert_eq!(list.params.len(), 3);
    assert!(!list.params[2].enabled);
    assert_eq!(list.headers[0].value.as_deref(), Some("{{API_SECRET}}"));
    assert_eq!(list.auth, None);
    assert_eq!(list.settings.timeout_ms, Some(5000));
    let after = &list.scripts.after_response;
    assert!(
        after.contains("pm.collectionVariables.set('firstId', pm.response.json().items[0].id);"),
        "{after}"
    );
    assert!(
        after.contains(
            "pm.test('res.status eq 200', () => pm.expect(pm.response.code).to.eql(200));"
        ),
        "{after}"
    );

    let login = request(&bundle, "Log in");
    assert_eq!(login.auth.as_ref().unwrap().kind, "none");
    assert!(login.body.text.contains("\"{{?Username}}\""));
    let graphql = request(&bundle, "Stock query");
    assert_eq!(graphql.body.kind, BodyKind::GraphQl);
    assert_eq!(graphql.body.query, "query {\n  stock\n}");
    let upload = request(&bundle, "Tải lên");
    assert_eq!(upload.body.parts[0].content_type, "text/plain");
    assert_eq!(upload.body.parts[1].kind, PartKind::File);
    assert_eq!(upload.body.parts[1].files, ["/tmp/a.png", "/tmp/b.png"]);
    assert!(!upload.body.parts[2].enabled);

    let notes = notes(&bundle).join("\n");
    for words in [
        "Broken.bru: the .bru file is invalid",
        "gRPC: only HTTP and GraphQL requests are imported",
        "dynamic variable $randomNothing is not supported",
        "Thu: secret variable token has no value",
    ] {
        assert!(notes.contains(words), "{words}: {notes}");
    }
    assert!(!written(&bundle).contains("bi-mat-trong-dot-env-41"));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_imported_tests_and_assertions_pass_against_a_server() {
    let server = Server::start();
    server.reply("/login", Reply::json(&json!({ "token": "phien-moi" })));
    server.reply(
        "/orders/hn",
        Reply::json(&json!({ "items": [{ "id": 7, "name": "Cà phê" }] })),
    );
    let mut bundle = bru_folder().read("bruno.json", "bruno.json").unwrap();
    // Signing in comes first so the token exists, and only the two requests the test needs are kept.
    bundle.collections[0].children.truncate(2);
    bundle.collections[0].children.reverse();
    let results = run(&bundle, &server).await;
    assert!(
        results.iter().all(|one| one.starts_with('+')),
        "{results:#?}"
    );
    assert_eq!(results.len(), 9, "{results:#?}");
    let sent = server.requests();
    assert_eq!(sent[1].header("Authorization"), Some("Bearer phien-moi"));
    assert_eq!(sent[1].header("X-Key"), Some("bi-mat-trong-dot-env-41"));
    assert_eq!(sent[1].header("X-Folder"), Some("vn"));
}

#[test]
fn an_open_collection_folder_is_read_the_same_way() {
    let bundle = open_folder()
        .read("opencollection.yml", "opencollection.yml")
        .unwrap();
    assert_eq!(
        places(&bundle),
        [
            "Open warehouse",
            "Open warehouse / Users",
            "Open warehouse / Users / List users"
        ]
    );
    assert_eq!(
        collection_variables(&bundle),
        ["shop=hn", "token*=token-viet-thang-trong-file-88"]
    );
    assert_eq!(
        variables(&bundle.environments[0].variables),
        ["base_url=__BASE__", "port=8080", "api_key*="]
    );
    assert_eq!(bundle.environments[0].color, "#00ff00");
    let users = request(&bundle, "List users");
    assert_eq!(users.method, "POST");
    assert_eq!(users.body.text, r#"{"n": 2}"#);
    assert_eq!(users.saved_bodies.len(), 2);
    assert!(!users.headers[1].enabled);
    assert_eq!(users.settings.follow_redirects, Some(false));
    assert_eq!(users.examples[0].response.status, 201);
    assert_eq!(
        users.scripts.before_request,
        "pm.collectionVariables.set('x', 1);"
    );
    let after = &users.scripts.after_response;
    for words in [
        "pm.environment.set('last', readBody());",
        "const readBody",
        "pm.test(\"status\"",
        "pm.test('res.body.n eq 2'",
    ] {
        assert!(after.contains(words), "{words}: {after}");
    }
}

#[test]
fn an_exported_json_file_is_read_the_same_way() {
    let export = include_str!("../../tests/fixtures/bruno/export.json");
    assert_eq!(format_of("x.json", export.as_bytes()), Some("bruno"));
    let bundle = read("x.json", export.as_bytes()).unwrap();
    assert_eq!(
        places(&bundle),
        [
            "Kho xuất",
            "Kho xuất / F",
            "Kho xuất / F / A",
            "Kho xuất / F / G"
        ]
    );
    let a = request(&bundle, "A");
    assert_eq!(a.url, "https://a.test/x");
    assert_eq!(a.params.len(), 1);
    assert_eq!(a.body.kind, BodyKind::Form);
    assert!(!a.headers[0].enabled);
    assert!(a.scripts.after_response.contains("pm.response.json().id"));
    let g = request(&bundle, "G");
    let auth = &g.auth.as_ref().unwrap().params;
    assert_eq!(auth["grant_type"], "password_credentials");
    assert_eq!(auth["password"], "{{password}}");
}

#[tokio::test(flavor = "multi_thread")]
async fn assertions_without_an_operator_and_blocks_naming_the_same_thing_still_run() {
    let server = Server::start();
    server.reply("/x", Reply::json(&json!({ "message": "Xong rồi" })));
    let source = format!(
        "meta {{\n  name: A\n}}\n\nget {{\n  url: {}\n}}\n\n\
         assert {{\n  res.status: 200\n  res.body.message: Xong rồi\n}}\n\n\
         script:post-response {{\n  const data = res.body;\n}}\n\n\
         tests {{\n  const data = res.getBody();\n  test(\"có lời\", () => expect(data.message).to.be.a(\"string\"));\n}}\n",
        server.url("/x")
    );
    let bundle = read("a.bru", source.as_bytes()).unwrap();
    assert!(notes(&bundle).is_empty(), "{:?}", notes(&bundle));
    let results = run(&bundle, &server).await;
    assert_eq!(results.len(), 3, "{results:#?}");
    assert!(
        results.iter().all(|one| one.starts_with('+')),
        "{results:#?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn running_another_request_by_its_path_still_works() {
    let server = Server::start();
    server.reply("/login", Reply::json(&json!({ "token": "t" })));
    server.reply("/orders", Reply::json(&json!([])));
    let request = |name: &str, path: &str, script: &str| {
        json!({ "name": name, "type": "http-request",
            "request": { "method": "GET", "url": server.url(path), "script": { "req": script } } })
    };
    let export = json!({ "version": "1", "name": "K", "items": [
        request("Đơn", "/orders",
            "if (!bru.getVar('t')) await bru.runRequest('Auth/Đăng nhập');\n\
             const kept = await bru.runRequest('Auth/Đăng nhập');"),
        { "name": "Auth", "type": "folder", "items": [request("Đăng nhập", "/login", "")] },
    ]})
    .to_string();
    let mut bundle = read("k.json", export.as_bytes()).unwrap();
    let notes = notes(&bundle).join("\n");
    // The shapes differ when the call's result is used, so leave it for the user to fix.
    assert!(notes.contains("bru.runRequest (line 2)"), "{notes}");
    assert!(!notes.contains("line 1"), "{notes}");
    let orders = &mut bundle.collections[0].children;
    orders.sort_by_key(|one| one.doc.name() != "Đơn");
    let Doc::Request(doc) = std::sync::Arc::make_mut(&mut orders[0].doc) else {
        panic!("not a request")
    };
    let script = &mut doc.scripts.before_request;
    assert!(
        script.starts_with("if (!pm.variables.get('t')) await pm.execution.runRequest("),
        "{script}"
    );
    script.truncate(script.find('\n').unwrap_or(script.len()));
    run(&bundle, &server).await;
    let paths: Vec<String> = server
        .requests()
        .iter()
        .map(|one| one.target().to_owned())
        .collect();
    assert_eq!(paths[..2], ["/login", "/orders"], "{paths:?}");
}

#[test]
fn single_bru_files_are_recognized() {
    let request = "meta {\n  name: Lẻ\n}\n\nget {\n  url: https://a.test\n}\n";
    let bundle = read("le.bru", request.as_bytes()).unwrap();
    assert_eq!(places(&bundle), ["le", "le / Lẻ"]);
    let environment = read("Thu.bru", b"vars {\n  a: 1\n}\n").unwrap();
    assert_eq!(environment.environments[0].name, "Thu");
    assert!(environment.collections.is_empty());
}

/// A script reading an environment variable gets the value from the `.env` file, and a missing one must be named.
#[tokio::test(flavor = "multi_thread")]
async fn a_script_reading_the_process_environment_finds_the_value() {
    let server = Server::start();
    let source = format!(
        "meta {{\n  name: A\n}}\n\nget {{\n  url: {}\n}}\n\n\
         headers {{\n  X-Key: {{{{khoa}}}}\n}}\n\n\
         script:pre-request {{\n  bru.setVar('khoa', bru.getProcessEnv('KHOA_KHO') + process.env.DUOI);\n  \
         bru.setVar('b', process.env['THIEU'] || bru.getProcessEnv(\"KHONG_CO\"));\n}}\n",
        server.url("/x")
    );
    let source: &'static str = source.leak();
    let files = Files::new(&[
        ("bruno.json", r#"{"version":"1","name":"K"}"#),
        ("a.bru", source),
        (".env", "KHOA_KHO=bi-mat-script-52\nDUOI=-het\n"),
    ]);
    let bundle = files.read("bruno.json", "bruno.json").unwrap();
    assert!(!written(&bundle).contains("bi-mat-script-52"));
    assert!(run(&bundle, &server).await.is_empty());
    assert_eq!(
        server.requests()[0].header("X-Key"),
        Some("bi-mat-script-52-het")
    );
    let notes = notes(&bundle).join("\n");
    assert!(
        notes.contains("KHONG_CO is not in the .env file"),
        "{notes}"
    );
}

#[test]
fn oauth_keeps_where_the_token_goes_and_says_what_it_drops() {
    let bru = "meta {\n  name: A\n}\n\nget {\n  url: https://a.test\n  auth: oauth2\n}\n\n\
        auth:oauth2 {\n  grant_type: client_credentials\n  refresh_token_url: https://a.test/refresh\n  \
        token_placement: url\n  token_query_key: access_token\n}\n\n\
        auth:oauth2:additional_params:access_token_req:body {\n  audience: kho\n}\n";
    let export = json!({ "version": "1", "name": "K", "items": [
        { "name": "A", "type": "http-request", "request": { "method": "GET", "url": "https://a.test",
          "auth": { "mode": "oauth2", "oauth2": {
              "grantType": "client_credentials", "refreshTokenUrl": "https://a.test/refresh",
              "tokenPlacement": "url", "tokenQueryKey": "access_token",
              "additionalParameters": { "token": [{ "name": "audience", "value": "kho" }] },
          } } } },
    ]})
    .to_string();
    for (name, text) in [("a.bru", bru), ("a.json", &export)] {
        let bundle = read(name, text.as_bytes()).unwrap();
        let auth = request_auth(&bundle, "A");
        assert_eq!(auth["refreshTokenUrl"], "https://a.test/refresh", "{name}");
        assert_eq!(auth["addTokenTo"], "queryParams", "{name}");
        assert!(
            notes(&bundle).join("\n").contains("extra OAuth 2.0 params"),
            "{name}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn folders_with_the_same_variable_each_keep_their_value() {
    let server = Server::start();
    let request = |name: &str| {
        json!({ "name": name, "type": "http-request",
            "request": { "method": "GET", "url": format!("{}/{name}/{{{{kho}}}}", server.url("")) } })
    };
    let folder = |name: &str, value: &str| {
        json!({ "name": name, "type": "folder", "items": [request(name)], "root": { "request": {
            "vars": { "req": [
                { "name": "kho", "value": value, "enabled": true },
                { "name": "cu", "value": "x", "enabled": false },
            ] } } } })
    };
    let export = json!({ "version": "1", "name": "K",
        "items": [folder("a", "mot"), folder("b", "hai"), request("c")] });
    let bundle = read("k.json", export.to_string().as_bytes()).unwrap();
    assert_eq!(run(&bundle, &server).await, Vec::<String>::new());
    let mut sent: Vec<String> = server
        .requests()
        .iter()
        .map(|one| one.target().to_owned())
        .collect();
    sent.sort();
    assert_eq!(sent, ["/a/mot", "/b/hai", "/c/mot"]);
}

#[test]
fn certificates_and_proxy_of_the_collection_are_not_dropped_silently() {
    let config = r#"{"version":"1","name":"K","proxy":{"enabled":true},"clientCertificates":{"certs":[{"domain":"a"}]}}"#;
    let bundle = Files::new(&[("bruno.json", config)])
        .read("bruno.json", "bruno.json")
        .unwrap();
    let notes = notes(&bundle).join("\n");
    assert!(
        notes.contains("client certificates") && notes.contains("proxy"),
        "{notes}"
    );
}

#[test]
fn a_websocket_keeps_its_messages_and_hides_its_secrets() {
    let bru = include_bytes!("../../tests/fixtures/bruno/socket.bru");
    let bundle = read("socket.bru", bru).unwrap();
    let feed = socket(&bundle, "Feed");
    assert_eq!(feed.url, "wss://{{host}}/feed");
    assert_eq!(feed.params[0].name, "room");
    assert_eq!(feed.headers[0].name, "X-Client");
    let saved = saved_messages(feed);
    assert!(
        saved[0].starts_with("subscribe (Json): {\"token\": \"{{"),
        "{saved:?}"
    );
    assert_eq!(saved[1], "ping (Text): ping");
    let kept = written(&bundle);
    assert!(!kept.contains("fake-fixture-token"), "{kept}");
}

#[test]
fn websockets_are_read_from_the_export_and_the_yaml_of_a_collection() {
    let export = json!({
        "name": "Kho", "version": "1", "items": [{
            "type": "ws-request", "name": "Feed", "seq": 1,
            "request": {
                "url": "wss://kho.test/feed",
                "headers": [{ "name": "X-Client", "value": "desk", "enabled": true }],
                "body": { "mode": "ws", "ws": [{ "name": "hello", "type": "text", "content": "hi" }] },
            },
        }],
    });
    let bundle = read("x.json", export.to_string().as_bytes()).unwrap();
    let feed = socket(&bundle, "Feed");
    assert_eq!(feed.url, "wss://kho.test/feed");
    assert_eq!(saved_messages(feed), ["hello (Text): hi"]);

    let yaml = "opencollection: 1.0.0\ninfo:\n  name: Kho\nitems:\n  - info:\n      name: Live\n      type: websocket\n    websocket:\n      url: wss://kho.test/live\n      message:\n        type: json\n        data: '{\"a\": 1}'\n";
    let bundle = read("opencollection.yml", yaml.as_bytes()).unwrap();
    let live = socket(&bundle, "Live");
    assert_eq!(saved_messages(live), ["Message 1 (Json): {\"a\": 1}"]);
}
