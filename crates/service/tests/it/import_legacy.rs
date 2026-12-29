//! Imports SoapUI projects, JMeter test plans and WSDL, then really sends to the test server.

use std::{fs, path::PathBuf};

use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};

use crate::support::{Bench, runs::run};

const SOAPUI: &str =
    include_str!("../../../exchange/tests/fixtures/soapui/shop-soapui-project.xml");
const JMETER: &str = include_str!("../../../exchange/tests/fixtures/jmeter/shop.jmx");
const CUSTOMERS: &str = include_str!("../../../exchange/tests/fixtures/jmeter/customers.csv");
const WSDL: &str = include_str!("../../../spec/tests/fixtures/wsdl/warehouse.wsdl");
const TYPES: &str = include_str!("../../../spec/tests/fixtures/wsdl/xsd/types.xsd");
const CODES: &str = include_str!("../../../spec/tests/fixtures/wsdl/xsd/codes.xsd");

fn write_file(bench: &Bench, name: &str, text: &str) -> PathBuf {
    let dir = bench.data_dir().parent().unwrap().join("dự án cũ");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    fs::write(&path, text).unwrap();
    path
}

/// Reads a source and imports the first collection. Returns the plan.
async fn import(bench: &Bench, source: Value) -> Value {
    let params = json!({ "id": "lần", "sources": [source] });
    let plan = bench.call("import.read", params).await;
    let choice = json!({ "file": plan["files"][0]["id"], "collections": ["add"] });
    let params = json!({ "id": "lần", "choices": [choice] });
    bench.call("import.apply", params).await;
    plan
}

async fn id_of(bench: &Bench, name: &str) -> String {
    let tree = bench.call("workspace.tree", json!({})).await;
    let nodes = tree["nodes"].as_object().unwrap();
    let found = nodes.iter().find(|(_, node)| node["name"] == name);
    found
        .unwrap_or_else(|| panic!("there is no {name}: {tree:#}"))
        .0
        .clone()
}

async fn doc(bench: &Bench, name: &str) -> Value {
    let id = id_of(bench, name).await;
    bench.call("item.read", json!({ "id": id })).await["doc"].clone()
}

/// Sends a saved request, like pressing Send on its tab.
async fn send(bench: &Bench, name: &str) -> Value {
    let id = id_of(bench, name).await;
    let mut doc = bench.call("item.read", json!({ "id": id })).await["doc"].clone();
    doc.as_object_mut().unwrap().remove("kind");
    bench.send(json!({ "doc": doc, "item": id })).await
}

/// Runs the saved run setup with the collection's data file.
async fn run_saved_data(bench: &Bench, collection: &str) -> Value {
    let id = id_of(bench, collection).await;
    let saved = doc(bench, collection).await["runs"].clone();
    let mut runs = saved.as_array().unwrap().iter();
    let config = runs.find(|run| run["data"].as_str().is_some_and(|path| !path.is_empty()));
    let config = config.unwrap_or_else(|| panic!("{saved:#}"));
    // A saved run listing no items runs the whole collection.
    let targets = match config["items"].as_array() {
        Some(items) if !items.is_empty() => items.clone(),
        _ => vec![json!(id)],
    };
    run(bench, json!({ "targets": targets, "config": config })).await
}

fn assert_passed(report: &Value) {
    let tests = report["tests"].as_array().unwrap();
    assert!(!tests.is_empty(), "{report:#}");
    assert!(
        tests.iter().all(|test| test["state"] == "passed"),
        "{report:#}"
    );
}

fn assert_not_written(bench: &Bench, secrets: &[&str]) {
    let files = bench.files();
    for secret in secrets {
        assert!(!files.contains(secret), "{secret} is in the file: {files}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_wsdl_link_brings_its_schema_and_sends_a_soap_call() {
    let bench = Bench::new().await;
    let server = Server::start();
    let wsdl = WSDL.replace("http://kho.example:8080", &server.url(""));
    server.reply("/ws/kho.wsdl", Reply::new(200).body(wsdl));
    server.reply("/ws/xsd/types.xsd", Reply::new(200).body(TYPES));
    server.reply("/ws/xsd/codes.xsd", Reply::new(200).body(CODES));
    let answer = "<soapenv:Envelope xmlns:soapenv=\"http://schemas.xmlsoap.org/soap/envelope/\">\
        <soapenv:Body><ok/></soapenv:Body></soapenv:Envelope>";
    let xml = Reply::new(200)
        .header("Content-Type", "text/xml")
        .body(answer);
    server.reply("/ws/kho", xml);
    let link = server.url("/ws/kho.wsdl");
    import(&bench, json!({ "type": "text", "text": link })).await;

    let report = send(&bench, "TraCuu").await;
    assert_eq!(report["response"]["status"], 200, "{report:#}");
    assert_eq!(report["response"]["language"], "xml");
    let sent = server.requests().pop().unwrap();
    assert_eq!(sent.target(), "/ws/kho");
    assert_eq!(sent.header("soapaction"), Some("\"urn:kho/TraCuu\""));
    assert_eq!(sent.header("content-type"), Some("text/xml; charset=utf-8"));
    assert!(sent.text().contains("<soapenv:Body>"), "{}", sent.text());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_wsdl_policy_is_filled_in_at_send_time() {
    let bench = Bench::new().await;
    let server = Server::start();
    let policy = r#"<wsp:Policy xmlns:wsp="urn:wsp" xmlns:sp="urn:sp">
<sp:IncludeTimestamp/><sp:UsernameToken><sp:HashPassword/></sp:UsernameToken><sp:UsingAddressing/></wsp:Policy>
  <wsdl:service"#;
    let wsdl = WSDL
        .replace("http://kho.example:8080", &server.url(""))
        .replacen("<wsdl:service", policy, 1);
    server.reply("/ws/kho.wsdl", Reply::new(200).body(wsdl));
    server.reply("/ws/xsd/types.xsd", Reply::new(200).body(TYPES));
    server.reply("/ws/xsd/codes.xsd", Reply::new(200).body(CODES));
    server.reply("/ws/kho", Reply::new(200));
    let link = server.url("/ws/kho.wsdl");
    import(&bench, json!({ "type": "text", "text": link })).await;

    send(&bench, "TraCuu").await;
    let sent = server.requests().pop().unwrap().text();
    assert!(!sent.contains("{{"), "{sent}");
    for expected in [
        "#PasswordDigest\">",
        "<wsu:Expires>2",
        ">urn:uuid:",
        "/ws/kho</wsa:To>",
    ] {
        assert!(sent.contains(expected), "{expected}: {sent}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_soapui_project_passes_values_between_requests() {
    let bench = Bench::new().await;
    let server = Server::start();
    let login = "<soapenv:Envelope xmlns:soapenv=\"http://schemas.xmlsoap.org/soap/envelope/\">\
        <soapenv:Body><s:loginResponse xmlns:s=\"urn:shop\"><s:token>tk-bí-mật</s:token>\
        </s:loginResponse></soapenv:Body></soapenv:Envelope>";
    let xml = Reply::new(200)
        .header("Content-Type", "text/xml")
        .body(login);
    server.reply("/soap", xml);
    let order = r#"{"orderId":7,"status":"mới"}"#;
    server.reply("/api/orders", Reply::new(201).body(order));
    server.reply("/api/orders/7", Reply::new(200).body(order));
    let project = SOAPUI.replace("http://shop.test:8088", &server.url(""));
    let path = write_file(&bench, "shop.xml", &project);
    import(&bench, json!({ "type": "path", "path": path })).await;
    assert_not_written(&bench, &["Mật-khẩu-1", "bí mật"]);

    assert_passed(&send(&bench, "Đăng nhập").await);
    assert_passed(&send(&bench, "Tạo đơn").await);
    let sent = server.requests();
    assert!(sent[0].text().contains("<password>Mật-khẩu-1</password>"));
    assert!(sent[1].text().contains("tk-bí-mật"), "{}", sent[1].text());
    assert_not_written(&bench, &["tk-bí-mật"]);

    let opened = run_saved_data(&bench, "Cửa hàng 🛒").await;
    assert_eq!(opened["entry"]["counts"]["failed"], 0, "{opened:#}");
    let sent = server.requests();
    let bodies: Vec<String> = sent.iter().map(|one| one.text()).collect();
    assert!(
        bodies.iter().any(|body| body.contains("B,2")),
        "{bodies:#?}"
    );
    // The data source's password column must not override the project password.
    let logins = bodies.iter().filter(|body| body.contains("<login>"));
    for body in logins {
        assert!(body.contains("<password>Mật-khẩu-1</password>"), "{body}");
    }
}

#[path = "../../../exchange/tests/fixtures/sha1.rs"]
mod hash;

/// The password is only in the encrypted store, so scripts computing hashes must get it from there.
#[tokio::test(flavor = "multi_thread")]
async fn a_password_digest_is_computed_from_the_stored_secret() {
    use base64::{Engine as _, engine::general_purpose::STANDARD};

    let bench = Bench::new().await;
    let server = Server::start();
    server.reply("/soap", Reply::new(200));
    let project = format!(
        r#"<con:soapui-project name="Ký" xmlns:con="http://eviware.com/soapui/config">
<con:interface name="I" type="wsdl"><con:operation name="ping" action="urn:ping">
<con:call name="Gọi có WSS" outgoingWss="out"><con:endpoint>{}</con:endpoint>
<con:request><![CDATA[<e:Envelope xmlns:e="http://schemas.xmlsoap.org/soap/envelope/"><e:Body/></e:Envelope>]]></con:request>
</con:call></con:operation></con:interface>
<con:wssContainer><con:outgoing><con:name>out</con:name><con:entry type="Username" username="an" password="Mật-khẩu-7">
<con:configuration><passwordType>PasswordDigest</passwordType></con:configuration></con:entry></con:outgoing></con:wssContainer>
</con:soapui-project>"#,
        server.url("/soap")
    );
    let path = write_file(&bench, "ky.xml", &project);
    import(&bench, json!({ "type": "path", "path": path })).await;
    assert_not_written(&bench, &["Mật-khẩu-7"]);

    send(&bench, "ping").await;
    let sent = server.requests().pop().unwrap().text();
    let between = |start: &str| {
        let rest = &sent[sent.find(start).unwrap_or_else(|| panic!("{sent}"))..];
        let rest = &rest[rest.find('>').unwrap() + 1..];
        rest[..rest.find('<').unwrap()].to_owned()
    };
    let mut secret = STANDARD.decode(between("wsse:Nonce ")).unwrap();
    secret.extend(between("wsu:Created>").into_bytes());
    secret.extend("Mật-khẩu-7".as_bytes());
    assert_eq!(
        between("wsse:Password "),
        STANDARD.encode(hash::sha1(&secret)),
        "{sent}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_jmeter_plan_runs_with_its_data_file() {
    let bench = Bench::new().await;
    let server = Server::start();
    server.reply("/login", Reply::new(200).body(r#"{"token":"tk-9"}"#));
    let order = r#"{"status":"mới","orderId": 41,"customer":"an"}"#;
    server.reply("/orders", Reply::new(200).body(order));
    let url = server.url("");
    let (host, port) = url.trim_start_matches("http://").split_once(':').unwrap();
    let plan = JMETER.replace("shop.test", host).replace("8088", port);
    let path = write_file(&bench, "kho.jmx", &plan);
    write_file(&bench, "khach.csv", CUSTOMERS);
    import(&bench, json!({ "type": "path", "path": path })).await;
    assert_not_written(&bench, &["Mật-khẩu-1", "bí-mật-1"]);

    assert_passed(&send(&bench, "Đăng nhập").await);
    assert_passed(&send(&bench, "Tạo đơn").await);

    let opened = run_saved_data(&bench, "Kho hàng 📦").await;
    assert_eq!(opened["entry"]["counts"]["errors"], 0, "{opened:#}");
}

/// ReadyAPI saves projects as directories: the user picks the directory, not each file.
#[tokio::test(flavor = "multi_thread")]
async fn a_split_soapui_project_is_imported_from_its_folder() {
    let bench = Bench::new().await;
    let server = Server::start();
    server.reply("/s", Reply::new(200));
    let dir = bench.data_dir().parent().unwrap().join("dự án tách");
    let space = r#"xmlns:con="http://eviware.com/soapui/config""#;
    let files = [
        (
            "settings.xml",
            format!(r#"<con:soapui-project name="Tách" {space}/>"#),
        ),
        (
            "I.xml",
            format!(
                r#"<con:interface name="I" type="wsdl" {space}><con:endpoints><con:endpoint>{}</con:endpoint></con:endpoints><con:operation name="ping" action="urn:ping"/></con:interface>"#,
                server.url("/s")
            ),
        ),
        (
            "Bo/settings.xml",
            format!(r#"<con:testSuite name="Bộ" {space}/>"#),
        ),
        (
            "Bo/Mot.xml",
            format!(
                r#"<con:testCase name="Một" {space}><con:testStep type="request" name="Gọi một"><con:config><con:interface>I</con:interface><con:operation>ping</con:operation><con:request name="r"><con:request>&lt;a/&gt;</con:request></con:request></con:config></con:testStep></con:testCase>"#
            ),
        ),
    ];
    for (name, text) in files {
        let path = dir.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let plan = import(&bench, json!({ "type": "path", "path": dir })).await;
    assert_eq!(plan["files"].as_array().unwrap().len(), 1, "{plan:#}");
    send(&bench, "Gọi một").await;
    assert_eq!(server.requests().pop().unwrap().text(), "<a/>");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_data_file_never_replaces_one_already_there() {
    let bench = Bench::new().await;
    let theirs = bench.root().join("data/khach.csv");
    fs::create_dir_all(theirs.parent().unwrap()).unwrap();
    fs::write(&theirs, "của tôi\n1\n").unwrap();
    let path = write_file(&bench, "kho.jmx", JMETER);
    write_file(&bench, "khach.csv", CUSTOMERS);
    let plan = import(&bench, json!({ "type": "path", "path": path })).await;
    assert_eq!(fs::read_to_string(&theirs).unwrap(), "của tôi\n1\n");
    let ours = bench.root().join("data/khach-2.csv");
    assert!(ours.exists(), "{plan:#}");
    let saved = doc(&bench, "Kho hàng 📦").await["runs"].to_string();
    assert!(saved.contains("data/khach-2.csv"), "{saved}");

    bench.call("import.undo", json!({ "id": "lần" })).await;
    assert!(!ours.exists());
    assert!(theirs.exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn readyapi_environments_are_imported_and_drive_the_requests() {
    let server = Server::start();
    let bench = Bench::new().await;
    let environment = |name: &str| {
        format!(
            r#"<con:environment name="{name}"><con:service type="SOAP" name="I"><con:endpoint>{}</con:endpoint></con:service>
<con:property><con:name>region</con:name><con:value>{name}</con:value></con:property>
<con:property><con:name>token</con:name><con:value>kín-{name}</con:value></con:property></con:environment>"#,
            server.url(&format!("/{name}"))
        )
    };
    let project = format!(
        r#"<con:soapui-project name="P" activeEnvironment="qa" xmlns:con="http://eviware.com/soapui/config">
<con:interface name="I" type="wsdl" soapVersion="1_1"><con:operation name="ping" action="urn:ping"/></con:interface>
<con:testSuite name="S"><con:testCase name="C"><con:testStep type="request" name="Gọi vùng"><con:config><con:interface>I</con:interface><con:operation>ping</con:operation>
<con:request name="r"><con:endpoint>http://cu.test</con:endpoint><con:request>${{#Project#region}} ${{#Project#token}}</con:request></con:request></con:config></con:testStep></con:testCase></con:testSuite>
{}{}</con:soapui-project>"#,
        environment("qa"),
        environment("that"),
    );
    let path = write_file(&bench, "p-soapui-project.xml", &project);
    let params = json!({ "id": "lần", "sources": [{ "type": "path", "path": path }] });
    let plan = bench.call("import.read", params).await;
    let choice = json!({ "file": plan["files"][0]["id"], "collections": ["add"], "environments": ["add", "add"] });
    bench
        .call("import.apply", json!({ "id": "lần", "choices": [choice] }))
        .await;
    send(&bench, "Gọi vùng").await;
    let sent = server.requests().pop().unwrap();
    assert_eq!((sent.target(), sent.text().as_str()), ("/qa", "qa kín-qa"));
    let variables = doc(&bench, "P").await["variables"].clone();
    let variables = variables.as_array().unwrap().iter();
    let names: Vec<&str> = variables.map(|one| one["name"].as_str().unwrap()).collect();
    assert!(names.contains(&"token"), "{names:?}");

    let id = id_of(&bench, "Gọi vùng").await;
    let mut doc = bench.call("item.read", json!({ "id": id })).await["doc"].clone();
    doc.as_object_mut().unwrap().remove("kind");
    let other = id_of(&bench, "that").await;
    bench
        .send(json!({ "doc": doc, "item": id, "environment": other }))
        .await;
    let sent = server.requests().pop().unwrap();
    assert_eq!(
        (sent.target(), sent.text().as_str()),
        ("/that", "that kín-that")
    );
}

/// Importing into an existing collection keeps every run setup of the new folder, pointing at it.
#[tokio::test(flavor = "multi_thread")]
async fn saved_runs_follow_a_project_imported_into_a_collection() {
    let server = Server::start();
    let bench = Bench::new().await;
    for path in ["/một", "/hai"] {
        server.reply(path, Reply::new(200));
    }
    let step = |name: &str, path: &str| {
        format!(
            r#"<con:testSuite name="Trùng"><con:testCase name="C"><con:testStep type="httprequest" name="{name}"><con:config method="GET">
<con:endpoint>{}</con:endpoint></con:config></con:testStep></con:testCase></con:testSuite>"#,
            server.url(path)
        )
    };
    let project = format!(
        r#"<con:soapui-project name="P" xmlns:con="http://eviware.com/soapui/config">
<con:interface name="I" type="wsdl"><con:operation name="mẫu"><con:call name="1"><con:endpoint>{}</con:endpoint></con:call></con:operation></con:interface>
{}{}</con:soapui-project>"#,
        server.url("/mẫu"),
        step("Một", "/một"),
        step("Hai", "/hai"),
    );
    let path = write_file(&bench, "p.xml", &project);
    let source = json!({ "type": "path", "path": path });
    import(&bench, source.clone()).await;
    let root = id_of(&bench, "P").await;
    let saved = || async {
        let item = bench.call("item.read", json!({ "id": root })).await;
        item["doc"]["runs"].clone()
    };
    let first = saved().await;

    let params = json!({ "id": "sau", "sources": [source] });
    let plan = bench.call("import.read", params).await;
    let choice = json!({ "file": plan["files"][0]["id"], "collections": ["add"], "place": root });
    bench
        .call("import.apply", json!({ "id": "sau", "choices": [choice] }))
        .await;
    let runs = saved().await;
    assert_eq!(runs[1]["name"], "Test suites only (P)", "{runs:#}");
    for config in runs.as_array().unwrap() {
        let before = server.requests().len();
        run(
            &bench,
            json!({ "targets": config["items"], "config": config }),
        )
        .await;
        let sent = server.requests();
        let targets: Vec<&str> = sent[before..].iter().map(|one| one.target()).collect();
        assert_eq!(targets, ["/m%E1%BB%99t", "/hai"], "{config:#}");
    }

    bench.call("import.undo", json!({ "id": "sau" })).await;
    assert_eq!(saved().await, first);
}

/// The old project's password must not leak into files, the local database or what reaches the UI.
#[tokio::test(flavor = "multi_thread")]
async fn a_password_from_an_old_project_is_only_kept_encrypted() {
    let server = Server::start();
    let bench = Bench::new().await;
    server.reply("/api/orders", Reply::new(201));
    let project = SOAPUI.replace("http://shop.test:8088", &server.url(""));
    let path = write_file(&bench, "shop.xml", &project);
    let plan = import(&bench, json!({ "type": "path", "path": path })).await;
    let plan = plan.to_string();
    let collection = doc(&bench, "Cửa hàng 🛒").await.to_string();
    fn read(dir: &std::path::Path, into: &mut Vec<u8>) {
        for entry in fs::read_dir(dir).unwrap().flatten() {
            match entry.path() {
                path if path.is_dir() => read(&path, into),
                path => into.extend(fs::read(path).unwrap_or_default()),
            }
        }
    }
    let mut kept = vec![];
    read(&bench.data_dir(), &mut kept);
    let secret = "Mật-khẩu-1";
    assert!(!plan.contains(secret), "{plan}");
    assert!(!collection.contains(secret), "{collection}");
    assert!(
        !kept
            .windows(secret.len())
            .any(|part| part == secret.as_bytes())
    );
}
