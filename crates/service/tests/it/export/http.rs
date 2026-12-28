//! An exported `.http` file reimported must send exactly like the original, however files are split
//! and variables stored.

use s1post_testkit::Server;

use super::*;

const LAYOUTS: [(&str, &str); 4] = [
    ("collection", "inline"),
    ("collection", "envFile"),
    ("folder", "inline"),
    ("folder", "envFile"),
];

struct Source {
    bench: Bench,
    server: Server,
    collection: String,
    environment: String,
}

/// One auth type per level. A user name as the key with an empty password is how many payment APIs
/// work.
async fn source() -> Source {
    let server = Server::start();
    let bench = Bench::new().await;
    let shop = json!({
        "kind": "collection", "name": "Cửa hàng",
        "auth": { "type": "bearer", "token": "{{token}}" },
        "variables": [
            { "name": "base", "value": server.url("") },
            { "name": "loai", "value": "cà phê sữa" },
            { "name": "token", "secret": true },
        ],
    });
    let collection = bench.add(None, shop).await;
    let top = json!({
        "kind": "request", "name": "Xem", "method": "GET", "url": "{{base}}/xem?loai={{loai}}",
    });
    bench.add(Some(&collection), top).await;
    let orders = json!({
        "kind": "folder", "name": "Đơn",
        "auth": { "type": "basic", "username": "{{token}}", "password": "" },
    });
    let orders = bench.add(Some(&collection), orders).await;
    let create = json!({
        "kind": "request", "name": "Tạo", "method": "POST", "url": "{{base}}/don",
        "body": { "type": "json", "text": "{\"loai\": \"{{loai}}\", \"may\": \"{{host}}\"}" },
    });
    bench.add(Some(&orders), create).await;
    let old = json!({
        "kind": "folder", "name": "Cũ",
        "auth": { "type": "apikey", "key": "X-Khoa", "value": "{{pin}}", "in": "header" },
    });
    let old = bench.add(Some(&orders), old).await;
    let delete = json!({
        "kind": "request", "name": "Xóa", "method": "DELETE", "url": "{{base}}/don/1",
    });
    bench.add(Some(&old), delete).await;
    // A literal password becomes a variable on reimport, and it must not share a name with any
    // environment variable.
    let typed = json!({
        "kind": "request", "name": "Gửi đủ", "method": "GET", "url": "{{base}}/du",
        "auth": { "type": "basic", "username": "an", "password": "viet-thang-31" },
    });
    bench.add(Some(&old), typed).await;
    let environment = json!({
        "kind": "environment", "name": "Thử",
        "variables": [{ "name": "host", "value": "may-1" }, { "name": "pin", "secret": true }],
    });
    let environment = bench.add(None, environment).await;
    for (scope, name, value) in [(&collection, "token", TOKEN), (&environment, "pin", PIN)] {
        let params = json!({ "scope": scope, "name": name, "value": value, "secret": true });
        bench.call("variables.set", params).await;
    }
    Source {
        bench,
        server,
        collection,
        environment,
    }
}

/// Sends every request in the workspace and returns what the server got, by request name.
async fn sent(bench: &Bench, server: &Server, environment: &Value) -> BTreeMap<String, String> {
    let tree = bench.call("workspace.tree", json!({})).await;
    let mut seen = BTreeMap::new();
    for (id, node) in tree["nodes"].as_object().unwrap() {
        if node["kind"] != "request" {
            continue;
        }
        let doc = bench.call("item.read", json!({ "id": id })).await["doc"].clone();
        let before = server.requests().len();
        let request = json!({ "item": id, "doc": doc, "environment": environment });
        let report = bench.send(request).await;
        let requests = server.requests();
        let got = match requests.get(before) {
            Some(one) => format!(
                "{} {:?} {:?} {}",
                one.line,
                one.header("authorization"),
                one.header("x-khoa"),
                one.text(),
            ),
            None => format!("không gửi được: {}", report["error"]),
        };
        seen.insert(node["name"].as_str().unwrap().to_owned(), got);
    }
    seen
}

#[tokio::test(flavor = "multi_thread")]
async fn requests_brought_back_are_sent_exactly_like_the_originals() {
    let source = source().await;
    for environment in [json!(source.environment), Value::Null] {
        let wanted = sent(&source.bench, &source.server, &environment).await;
        assert_eq!(wanted.len(), 4, "{wanted:#?}");
        let mut items = vec![json!(source.collection)];
        items.extend((!environment.is_null()).then(|| environment.clone()));
        for (split, variables) in LAYOUTS {
            let case = format!("{split}, {variables}, môi trường {environment}");
            let folder = source.bench.dir().join(&case).join("xuat");
            let selection = json!({
                "items": items, "format": "http", "secrets": true, "localValues": true,
                "options": { "split": split, "variables": variables },
            });
            write(&source.bench, selection, &folder, json!({})).await;
            let copy = Bench::new().await;
            bring(&copy, &folder).await;
            let tree = copy.call("workspace.tree", json!({})).await;
            let environments = tree["environments"].as_array().unwrap();
            assert_eq!(environments.len(), 1, "{case}");
            let got = sent(&copy, &source.server, &environments[0]).await;
            assert_eq!(got, wanted, "{case}");
        }
    }
}
