use s1post_core::Scope;
use s1post_store::{Doc, RequestDoc, Tree};
use s1post_testkit::{Reply, Server};

use super::{LoadPlan, ThreadGroupKind, load_plans};
use crate::{Bundle, legacy::run_tests::run, testing};

const PLAN: &str = include_str!("../../tests/fixtures/jmeter/shop.jmx");
const DATA: &str = include_str!("../../tests/fixtures/jmeter/customers.csv");

fn read() -> Bundle {
    let files = testing::Files::new(&[("kho.jmx", PLAN), ("khach.csv", DATA)]);
    files.read("kho.jmx", "kho.jmx").unwrap()
}

fn names(tree: &Tree) -> Vec<&str> {
    tree.children.iter().map(|child| child.doc.name()).collect()
}

fn find<'a>(tree: &'a Tree, path: &[&str]) -> &'a Tree {
    path.iter().fold(tree, |tree, name| {
        let found = tree.children.iter().find(|child| child.doc.name() == *name);
        found.unwrap_or_else(|| panic!("no {name}: {:?}", names(tree)))
    })
}

fn request<'a>(bundle: &'a Bundle, path: &[&str]) -> &'a RequestDoc {
    match find(&bundle.collections[0], path).doc.as_ref() {
        Doc::Request(doc) => doc,
        other => panic!("{other:?}"),
    }
}

fn variables(bundle: &Bundle) -> Vec<(String, String, bool)> {
    let Doc::Collection(doc) = bundle.collections[0].doc.as_ref() else {
        panic!("expected a collection");
    };
    doc.variables
        .iter()
        .map(|one| {
            let value = one.value.as_ref().and_then(|value| value.as_str());
            (
                one.name.clone(),
                value.unwrap_or_default().to_owned(),
                one.secret,
            )
        })
        .collect()
}

fn header<'a>(doc: &'a RequestDoc, name: &str) -> Vec<&'a str> {
    doc.headers
        .iter()
        .filter(|one| one.name.eq_ignore_ascii_case(name))
        .filter_map(|one| one.value.as_deref())
        .collect()
}

#[test]
fn thread_groups_and_controllers_become_folders() {
    let bundle = read();
    let collection = &bundle.collections[0];
    assert_eq!(collection.doc.name(), "Kho hàng 📦");
    assert_eq!(names(collection), ["Chuẩn bị", "Người mua"]);
    assert_eq!(
        names(find(collection, &["Người mua"])),
        ["Đăng nhập", "Đơn hàng"]
    );
    assert_eq!(
        names(find(collection, &["Người mua", "Đơn hàng"])),
        ["Tạo đơn", "Xem đơn"]
    );
}

#[test]
fn settings_of_the_tree_reach_the_requests_below() {
    let bundle = read();
    let login = request(&bundle, &["Người mua", "Đăng nhập"]);
    assert_eq!(login.url, "{{baseUrl}}/login");
    assert_eq!(header(login, "Accept"), ["*/*"]);
    assert_eq!(header(login, "Authorization"), [""; 0]);
    assert_eq!(login.description, "Lấy token");
    assert!(
        login.body.text.contains("\"password\":\"{{password}}\""),
        "{}",
        login.body.text
    );
    assert!(login.body.text.contains("{{time_ms}}"));
    assert!(login.scripts.before_request.contains("time_ms"));
    let order = request(&bundle, &["Người mua", "Đơn hàng", "Tạo đơn"]);
    assert_eq!(header(order, "accept"), ["application/json"]);
    assert_eq!(header(order, "Authorization"), ["Bearer {{token}}"]);
    assert_eq!(header(order, "X-Kho"), ["Hà Nội"]);
    let form: Vec<(&str, &str)> = order
        .body
        .form
        .iter()
        .map(|one| (one.name.as_str(), one.value.as_deref().unwrap()))
        .collect();
    assert_eq!(form, [("sku", "{{sku}}"), ("ghi chú", "a&b")]);
    let see = request(&bundle, &["Người mua", "Đơn hàng", "Xem đơn"]);
    assert_eq!(see.url, "{{baseUrl}}/orders/{{orderId}}");
    assert_eq!(see.params[1].value.as_deref(), Some("{{random_1_9}}"));
    let all = variables(&bundle);
    assert!(
        all.contains(&("baseUrl".into(), "http://shop.test:8088".into(), false)),
        "{all:?}"
    );
    assert!(
        all.contains(&("password".into(), "Mật-khẩu-1".into(), true)),
        "{all:?}"
    );
}

#[test]
fn extractors_and_assertions_become_scripts() {
    let bundle = read();
    let login = request(&bundle, &["Người mua", "Đăng nhập"]);
    let after = &login.scripts.after_response;
    assert!(
        after.contains(
            "pm.collectionVariables.set(\"token\", asText(readJson()?.token) ?? \"KHÔNG_CÓ\");"
        ),
        "{after}"
    );
    assert!(after.contains("pm.test(\"Mã 200\""), "{after}");
    assert!(after.contains("to.eql(\"200\")"), "{after}");
    let see = request(&bundle, &["Người mua", "Đơn hàng", "Xem đơn"]);
    let after = &see.scripts.after_response;
    assert!(
        after.contains("pm.collectionVariables.set('seen', String(pm.response.code));"),
        "{after}"
    );
    assert!(
        see.description.contains("ctx.getThreadNum"),
        "{}",
        see.description
    );
}

#[test]
fn what_is_left_out_is_said() {
    let bundle = read();
    let notes: Vec<String> = bundle
        .notes
        .iter()
        .map(|note| format!("[{}] {}", note.place, note.text))
        .collect();
    let notes = notes.join("\n");
    for expected in [
        "disabled elements skipped: 1",
        "JDBCSampler could not be converted",
        "users: 5, ramp-up: 10 s, iterations per user: 3",
        "the 300 ms pause of Constant Timer",
        "could not be converted, the code is in the description",
        "column token looks like a password or token",
    ] {
        assert!(notes.contains(expected), "{expected}: {notes}");
    }
}

#[test]
fn the_csv_file_beside_the_plan_comes_with_a_header() {
    let bundle = read();
    // The second file repeats rows to cover the 15 iterations of the suggested run.
    assert_eq!(bundle.files.len(), 2);
    assert_eq!(bundle.files[0].path, "data/khach.csv");
    assert_eq!(bundle.files[0].text, "khach\nbà Tám\nan\n");
    let Doc::Collection(doc) = bundle.collections[0].doc.as_ref() else {
        panic!("expected a collection");
    };
    assert_eq!(doc.runs[0].data, "data/khach.csv");
    assert_eq!(
        doc.runs[0].items,
        [bundle.collections[0].children[1].id.clone()]
    );
}

#[test]
fn a_thread_group_suggests_how_to_run_it() {
    let bundle = read();
    let Doc::Collection(doc) = bundle.collections[0].doc.as_ref() else {
        panic!("expected a collection");
    };
    let names: Vec<&str> = doc.runs.iter().map(|run| run.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Data khach.csv",
            "From JMeter: Người mua (users: 5, iterations each: 3)"
        ]
    );
    let run = &doc.runs[1];
    assert_eq!(
        (run.iterations, run.threads, run.delay_ms),
        (Some(15), 5, 300)
    );
    assert_eq!(run.data, bundle.files[1].path);
    assert_eq!(bundle.files[1].text.lines().count(), 16);
    assert_eq!(run.items, [bundle.collections[0].children[1].id.clone()]);
}

#[test]
fn the_load_settings_can_be_read_on_their_own() {
    let plans = load_plans(PLAN.as_bytes()).unwrap();
    assert_eq!(
        plans[0],
        LoadPlan {
            name: "Người mua".into(),
            kind: ThreadGroupKind::Main,
            users: 5,
            users_text: None,
            ramp_up_secs: 10,
            loops: Some(3),
            loops_text: None,
            duration_secs: None,
            delay_secs: 0,
        }
    );
    assert_eq!(plans[1].kind, ThreadGroupKind::Setup);
}

#[tokio::test]
async fn the_converted_plan_passes_in_the_runner() {
    let bundle = read();
    let server = Server::start();
    server.reply("/health", Reply::new(200));
    server.reply("/login", Reply::new(200).body(r#"{"token":"phiên-9"}"#));
    server.reply(
        "/orders",
        Reply::new(201).body(r#"{"status":"mới","orderId": 41,"customer":"an"}"#),
    );
    server.reply(
        "/orders/41",
        Reply::new(200).body(r#"{"status":"đã nhận"}"#),
    );
    let ran = run(
        bundle.collections[0].clone(),
        &server,
        vec![Scope::default()],
    )
    .await;
    assert_eq!(ran.errors, Vec::<String>::new());
    let failed: Vec<&String> = ran
        .tests
        .iter()
        .filter(|test| test.starts_with('-'))
        .collect();
    assert!(failed.is_empty(), "{failed:#?}");
    let sent = server.requests();
    assert_eq!(sent[2].header("authorization"), Some("Bearer phiên-9"));
    assert!(
        sent[3].target().starts_with("/orders/41?khach=an&n="),
        "{}",
        sent[3].target()
    );
}
