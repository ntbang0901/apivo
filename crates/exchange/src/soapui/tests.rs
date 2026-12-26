use s1post_store::{Doc, RequestDoc, Tree};

use crate::{Bundle, testing};

const PROJECT: &str = include_str!("../../tests/fixtures/soapui/shop-soapui-project.xml");

fn read(text: &str) -> Bundle {
    testing::read("shop-soapui-project.xml", text.as_bytes()).unwrap()
}

fn find<'a>(tree: &'a Tree, path: &[&str]) -> &'a Tree {
    path.iter().fold(tree, |tree, name| {
        let found = tree.children.iter().find(|child| child.doc.name() == *name);
        found.unwrap_or_else(|| panic!("không có {name}: {:?}", names(tree)))
    })
}

fn names(tree: &Tree) -> Vec<&str> {
    tree.children.iter().map(|child| child.doc.name()).collect()
}

fn request<'a>(bundle: &'a Bundle, path: &[&str]) -> &'a RequestDoc {
    match find(&bundle.collections[0], path).doc.as_ref() {
        Doc::Request(doc) => doc,
        other => panic!("{other:?}"),
    }
}

fn notes(bundle: &Bundle) -> String {
    let lines: Vec<String> = bundle
        .notes
        .iter()
        .map(|note| format!("[{}] {}", note.place, note.text))
        .collect();
    lines.join("\n")
}

fn variables(bundle: &Bundle) -> Vec<(String, String, bool)> {
    let Doc::Collection(doc) = bundle.collections[0].doc.as_ref() else {
        panic!("phải là collection");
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

#[test]
fn suites_cases_and_steps_keep_their_order() {
    let bundle = read(PROJECT);
    let collection = &bundle.collections[0];
    assert_eq!(collection.doc.name(), "Cửa hàng 🛒");
    assert_eq!(names(collection), ["Bộ đặt hàng", "Interface"]);
    let case = find(collection, &["Bộ đặt hàng", "Đặt một món"]);
    assert_eq!(names(case), ["Đăng nhập", "Tạo đơn", "Xem đơn"]);
    assert_eq!(
        names(find(collection, &["Interface"])),
        ["ShopSoap", "Shop REST"]
    );
}

#[test]
fn properties_become_variables_and_passwords_secret_ones() {
    let bundle = read(PROJECT);
    let all = variables(&bundle);
    assert!(
        all.contains(&("baseUrl".into(), "http://shop.test:8088".into(), false)),
        "{all:?}"
    );
    assert!(
        all.contains(&("user".into(), "an".into(), false)),
        "{all:?}"
    );
    assert!(
        all.contains(&("password".into(), "Mật-khẩu-1".into(), true)),
        "{all:?}"
    );
    assert!(
        all.contains(&("token".into(), String::new(), true)),
        "{all:?}"
    );
    let text = format!("{:?}", bundle.collections);
    assert_eq!(
        text.matches("Mật-khẩu-1").count(),
        1,
        "chỉ còn ở biến: {text}"
    );
}

#[test]
fn a_soap_step_keeps_its_envelope_headers_and_checks() {
    let bundle = read(PROJECT);
    let login = request(&bundle, &["Bộ đặt hàng", "Đặt một món", "Đăng nhập"]);
    assert_eq!(login.method, "POST");
    assert_eq!(login.url, "{{baseUrl}}/soap");
    assert!(
        login.body.text.contains("<user>{{user}}</user>"),
        "{}",
        login.body.text
    );
    assert!(
        login
            .body
            .text
            .contains("<password>{{password}}</password>"),
        "{}",
        login.body.text
    );
    let headers: Vec<(&str, &str)> = login
        .headers
        .iter()
        .map(|one| (one.name.as_str(), one.value.as_deref().unwrap()))
        .collect();
    assert_eq!(
        headers,
        [
            ("Content-Type", "text/xml; charset=utf-8"),
            ("SOAPAction", "\"urn:shop/login\""),
            ("X-Kho", "Hà Nội")
        ]
    );
    let after = &login.scripts.after_response;
    for expected in [
        "Mã trạng thái là 200",
        "Không có SOAP Fault",
        r#"Có chữ \"loginResponse\""#,
        "pm.collectionVariables.set(\"token\"",
    ] {
        assert!(after.contains(expected), "{expected}: {after}");
    }
}

#[test]
fn a_rest_step_uses_the_resource_it_names() {
    let bundle = read(PROJECT);
    let order = request(&bundle, &["Bộ đặt hàng", "Đặt một món", "Tạo đơn"]);
    assert_eq!(order.method, "POST");
    assert_eq!(order.url, "{{baseUrl}}/api/orders");
    assert!(
        order.body.text.contains("\"token\": \"{{token}}\""),
        "{}",
        order.body.text
    );
    let script = &order.scripts.after_response;
    assert!(
        script.contains(
            "pm.collectionVariables.set(\"Tạo_đơn_1\", asText(pm.response.json()?.orderId));"
        ),
        "{script}"
    );
    let see = request(&bundle, &["Bộ đặt hàng", "Đặt một món", "Xem đơn"]);
    assert_eq!(see.url, "{{baseUrl}}/api/orders/:id");
    assert_eq!(see.path_params[0].value.as_deref(), Some("{{Tạo_đơn_1}}"));
    assert_eq!(see.params[0].name, "lang");
    assert_eq!(see.params[0].value.as_deref(), Some("vi"));
}

#[test]
fn what_cannot_be_converted_is_said_and_kept() {
    let bundle = read(PROJECT);
    let notes = notes(&bundle);
    for expected in [
        "1 bước test đang tắt",
        "bước Groovy không chuyển được",
        "data source",
        "1 load test không được chuyển",
        "Chỉ test suite",
        "loại \"goto\"",
    ] {
        assert!(notes.contains(expected), "{expected}: {notes}");
    }
    let see = request(&bundle, &["Bộ đặt hàng", "Đặt một món", "Xem đơn"]);
    assert!(see.description.contains("log.info"), "{}", see.description);
}

#[test]
fn a_data_source_becomes_a_file_and_a_way_to_run_it() {
    let bundle = read(PROJECT);
    assert_eq!(bundle.files.len(), 1, "{:?}", bundle.files);
    let file = &bundle.files[0];
    assert!(
        file.path.starts_with("data/") && file.path.ends_with(".csv"),
        "{}",
        file.path
    );
    assert_eq!(file.text, "sku,qty,password\nA-1,2,\n\"B,2\",1,\n");
    let Doc::Collection(doc) = bundle.collections[0].doc.as_ref() else {
        panic!("phải là collection");
    };
    let run = doc.runs.iter().find(|run| !run.data.is_empty()).unwrap();
    assert_eq!(run.data, file.path);
    assert_eq!(run.items.len(), 1);
    let order = request(&bundle, &["Bộ đặt hàng", "Đặt một món", "Tạo đơn"]);
    assert!(order.body.text.contains("{{sku}}"), "{}", order.body.text);
}

#[test]
fn a_composite_project_is_read_from_its_folder() {
    let root = r#"<con:soapui-project name="Tách" xmlns:con="http://eviware.com/soapui/config"/>"#;
    let interface = r#"<con:interface name="I" type="wsdl" soapVersion="1_2" xmlns:con="http://eviware.com/soapui/config">
  <con:endpoints><con:endpoint>http://a.test/s</con:endpoint></con:endpoints>
  <con:operation name="ping" action="urn:ping"><con:call name="Request 1"><con:request>&lt;a/&gt;</con:request></con:call></con:operation>
</con:interface>"#;
    let suite = r#"<con:testSuite name="Bộ" xmlns:con="http://eviware.com/soapui/config"/>"#;
    let case = |name: &str| {
        format!(
            r#"<con:testCase name="{name}" xmlns:con="http://eviware.com/soapui/config">
  <con:testStep type="request" name="Gọi {name}"><con:config><con:interface>I</con:interface><con:operation>ping</con:operation>
  <con:request name="r"><con:request>&lt;a/&gt;</con:request></con:request></con:config></con:testStep>
</con:testCase>"#
        )
    };
    let (first, second) = (case("Một"), case("Hai"));
    let files = testing::Files::new(&[
        ("settings.xml", root),
        ("I.xml", interface),
        ("Bo/settings.xml", suite),
        ("Bo/Hai.xml", second.leak()),
        ("Bo/Mot.xml", first.leak()),
        ("Bo/element.order", "Một\nHai\n"),
    ]);
    let bundle = files.read("settings.xml", "settings.xml").unwrap();
    let collection = &bundle.collections[0];
    assert_eq!(names(find(collection, &["Bộ"])), ["Một", "Hai"]);
    let call = request(&bundle, &["Bộ", "Một", "Gọi Một"]);
    assert!(
        call.headers[0]
            .value
            .as_deref()
            .unwrap()
            .contains("urn:ping")
    );
}

#[test]
fn broken_and_protected_projects_say_why() {
    let cut = &PROJECT[..PROJECT.len() / 2];
    let error = testing::read("a.xml", cut.as_bytes()).unwrap_err();
    assert!(
        error.at.is_some() && error.message.contains("chưa được đóng"),
        "{error:?}"
    );
    let locked = r#"<con:soapui-project name="x" xmlns:con="http://eviware.com/soapui/config"><con:encryptedContent>abc</con:encryptedContent></con:soapui-project>"#;
    let error = testing::read("a.xml", locked.as_bytes()).unwrap_err();
    assert!(error.message.contains("mật khẩu"), "{error:?}");
}
