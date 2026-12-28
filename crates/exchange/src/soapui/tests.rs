mod send;

use s1post_store::{Doc, RequestDoc, Tree};

use crate::{Bundle, testing};

const PROJECT: &str = include_str!("../../tests/fixtures/soapui/shop-soapui-project.xml");

fn read(text: &str) -> Bundle {
    testing::read("shop-soapui-project.xml", text.as_bytes()).unwrap()
}

fn find<'a>(tree: &'a Tree, path: &[&str]) -> &'a Tree {
    path.iter().fold(tree, |tree, name| {
        let found = tree.children.iter().find(|child| child.doc.name() == *name);
        found.unwrap_or_else(|| panic!("no {name}: {:?}", names(tree)))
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
        "Status code is 200",
        "No SOAP Fault",
        r#"Has text \"loginResponse\""#,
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
        "disabled test step entries skipped: 1",
        "the Groovy step could not be converted",
        "data source",
        "load test entries not converted: 1",
        "Test suites only",
        "step of type \"goto\"",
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
    assert_eq!(file.text, "sku,qty\nA-1,2\n\"B,2\",1\n");
    let Doc::Collection(doc) = bundle.collections[0].doc.as_ref() else {
        panic!("expected a collection");
    };
    let run = doc.runs.iter().find(|run| !run.data.is_empty()).unwrap();
    assert_eq!(run.data, file.path);
    assert_eq!(run.items.len(), 1);
    let order = request(&bundle, &["Bộ đặt hàng", "Đặt một món", "Tạo đơn"]);
    assert!(order.body.text.contains("{{sku}}"), "{}", order.body.text);
}

/// A test case with only data source steps, each a pair of name and `dataSource` with its columns.
fn with_sources(sources: &[(&str, &str, &str)], beside: &[(&'static str, &'static str)]) -> Bundle {
    let steps: String = sources
        .iter()
        .map(|(name, source, column)| {
            format!(
                r#"<con:testStep type="datasource" name="{name}"><con:config>{source}<con:property>{column}</con:property></con:config></con:testStep>"#
            )
        })
        .collect();
    let project = format!(
        r#"<con:soapui-project name="P" xmlns:con="http://eviware.com/soapui/config"><con:testSuite name="S"><con:testCase name="C">{steps}</con:testCase></con:testSuite></con:soapui-project>"#
    );
    let mut files = beside.to_vec();
    files.push(("p-soapui-project.xml", project.leak()));
    testing::Files::new(&files)
        .read("p-soapui-project.xml", "p-soapui-project.xml")
        .unwrap()
}

/// A one-column `dataSource` of type Grid.
fn grid(cells: &[&str]) -> String {
    let rows: String = cells
        .iter()
        .map(|cell| format!("<row><cell>{cell}</cell></row>"))
        .collect();
    format!(
        r#"<con:dataSource type="Grid"><con:configuration>{rows}</con:configuration></con:dataSource>"#
    )
}

fn data_runs(bundle: &Bundle) -> usize {
    let Doc::Collection(doc) = bundle.collections[0].doc.as_ref() else {
        panic!("expected a collection");
    };
    doc.runs.iter().filter(|run| !run.data.is_empty()).count()
}

#[test]
fn data_sources_of_a_case_share_one_file() {
    let (x, y) = (grid(&["1", "2", "3"]), grid(&["p"]));
    let bundle = with_sources(&[("X", &x, "x"), ("Y", &y, "y")], &[]);
    assert_eq!(bundle.files.len(), 1, "{:?}", bundle.files);
    assert_eq!(bundle.files[0].text, "x,y\n1,p\n2,p\n3,p\n");
    assert_eq!(data_runs(&bundle), 1);
}

#[test]
fn a_data_source_named_by_an_earlier_one_is_read_for_each_of_its_rows() {
    let outer = grid(&["a.csv", "b.csv", "thiếu.csv"]);
    let inner = r#"<con:dataSource type="File"><con:configuration><fileName>${Ngoài#file}</fileName></con:configuration></con:dataSource>"#;
    let bundle = with_sources(
        &[("Ngoài", &outer, "file"), ("Trong", inner, "id")],
        &[("a.csv", "1\n2\n"), ("b.csv", "3\n")],
    );
    assert_eq!(bundle.files[0].text, "file,id\na.csv,1\na.csv,2\nb.csv,3\n");
    assert_eq!(data_runs(&bundle), 1);
    let notes = notes(&bundle);
    assert!(
        notes.contains("left out of the data file: 1") && notes.contains("thiếu.csv"),
        "{notes}"
    );
}

#[test]
fn a_generated_data_source_says_when_its_values_were_made() {
    let source = r#"<con:dataSource type="Data Generator"><con:configuration><generatedDataCount>2</generatedDataCount><GeneratorType0>CUSTOM</GeneratorType0><PropertyName0>status</PropertyName0><CustomStringDataGeneratorFormatstatus>placed</CustomStringDataGeneratorFormatstatus></con:configuration></con:dataSource>"#;
    let bundle = with_sources(&[("Sinh", source, "status")], &[]);
    assert_eq!(bundle.files[0].text, "status\nplaced\nplaced\n");
    assert!(
        notes(&bundle).contains("generated once during import"),
        "{}",
        notes(&bundle)
    );
}

/// A SOAP project with two ReadyAPI environments, the active one being `active`.
fn with_environments(active: &str) -> Bundle {
    let environment = |name: &str, region: &str, password: &str| {
        format!(
            r#"<con:environment name="{name}"><con:service type="SOAP" name="Kho hàng"><con:endpoint>https://{name}.test/api/Kho.asmx</con:endpoint></con:service>
<con:property><con:name>region</con:name><con:value>{region}</con:value></con:property>
<con:property><con:name>clientsecret</con:name><con:value>{password}</con:value></con:property></con:environment>"#
        )
    };
    let environments = environment("qa", "miền Bắc", "Kín-qa-1234")
        + &environment("thật", "miền Nam", "Kín-that-5678");
    read(&format!(
        r#"<con:soapui-project name="P" activeEnvironment="{active}" xmlns:con="http://eviware.com/soapui/config">
<con:properties><con:property><con:name>region</con:name><con:value>chung</con:value></con:property></con:properties>
<con:interface name="Kho hàng" type="wsdl" soapVersion="1_1"><con:endpoints><con:endpoint>http://cu.test/Kho.asmx</con:endpoint></con:endpoints>
<con:operation name="ping" action="urn:ping"/></con:interface>
<con:testSuite name="S"><con:testCase name="C"><con:testStep type="request" name="Gọi"><con:config><con:interface>Kho hàng</con:interface><con:operation>ping</con:operation>
<con:request name="r"><con:endpoint>http://cu.test/Kho.asmx</con:endpoint><con:request>&lt;a k="Kín-qa-1234">${{#Project#region}}&lt;/a></con:request></con:request></con:config></con:testStep></con:testCase></con:testSuite>
{environments}</con:soapui-project>"#
    ))
}

fn value<'a>(variables: &'a [s1post_store::VariableDoc], name: &str) -> (&'a str, bool) {
    let found = variables.iter().find(|one| one.name == name);
    let found = found.unwrap_or_else(|| panic!("no {name}: {variables:?}"));
    let value = found.value.as_ref().and_then(|value| value.as_str());
    (value.unwrap_or_default(), found.secret)
}

#[test]
fn environments_of_readyapi_become_environments_of_the_app() {
    let bundle = with_environments("qa");
    let names: Vec<&str> = bundle
        .environments
        .iter()
        .map(|one| one.name.as_str())
        .collect();
    assert_eq!(names, ["qa", "thật"]);
    let Doc::Collection(doc) = bundle.collections[0].doc.as_ref() else {
        panic!("expected a collection");
    };
    assert_eq!(
        value(&doc.variables, "Kho_hàng_url"),
        ("https://qa.test/api/Kho.asmx", false)
    );
    assert_eq!(value(&doc.variables, "region"), ("miền Bắc", false));
    let other = &bundle.environments[1].variables;
    assert_eq!(
        value(other, "Kho_hàng_url"),
        ("https://thật.test/api/Kho.asmx", false)
    );
    assert_eq!(value(other, "region"), ("miền Nam", false));
    assert_eq!(value(other, "clientsecret"), ("Kín-that-5678", true));
    let sent = request(&bundle, &["S", "C", "Gọi"]);
    assert_eq!(sent.url, "{{Kho_hàng_url}}");
    assert!(sent.body.text.contains("{{region}}"), "{}", sent.body.text);
    assert_eq!(value(&doc.variables, "clientsecret"), ("Kín-qa-1234", true));
    assert!(
        sent.body.text.contains("{{clientsecret}}"),
        "{}",
        sent.body.text
    );
    let notes_text = notes(&bundle);
    // Two environments with the same variable name are listed once.
    assert!(
        !notes_text.contains("{{clientsecret}}, {{clientsecret}}"),
        "{notes_text}"
    );
    assert!(
        notes(&bundle).contains("environment \"qa\""),
        "{}",
        notes(&bundle)
    );
}

#[test]
fn without_an_active_environment_requests_keep_their_own_address() {
    let bundle = with_environments("Default environment");
    let Doc::Collection(doc) = bundle.collections[0].doc.as_ref() else {
        panic!("expected a collection");
    };
    assert_eq!(
        value(&doc.variables, "Kho_hàng_url"),
        ("http://cu.test/Kho.asmx", false)
    );
    assert_eq!(value(&doc.variables, "region"), ("chung", false));
    assert_eq!(request(&bundle, &["S", "C", "Gọi"]).url, "{{Kho_hàng_url}}");
}

/// The ReadyAPI layout: a separate file for each operation, resource and test case.
#[test]
fn a_composite_project_is_read_from_its_folder() {
    let space = r#"xmlns:con="http://eviware.com/soapui/config""#;
    let root = format!(r#"<con:soapui-project name="Tách" {space}/>"#);
    let soap = format!(
        r#"<con:interface name="I" type="wsdl" soapVersion="1_2" {space}>
  <con:endpoints><con:endpoint>http://a.test/s</con:endpoint></con:endpoints></con:interface>"#
    );
    let ping = format!(
        r#"<con:operation name="ping" action="urn:ping" {space}><con:call name="Request 1"><con:request>&lt;a/&gt;</con:request></con:call></con:operation>"#
    );
    let rest = format!(r#"<con:interface name="R" type="rest" {space}/>"#);
    let books = format!(
        r#"<con:resource name="Sách" path="/sach/{{ma}}" {space}>
  <con:parameters><con:parameter><con:name>ma</con:name><con:value>7</con:value><con:style>TEMPLATE</con:style></con:parameter></con:parameters>
  <con:method name="Thêm" method="POST"><con:request name="Request 1"><con:endpoint>http://a.test</con:endpoint></con:request></con:method></con:resource>"#
    );
    let suite = format!(r#"<con:testSuite name="Bộ" {space}/>"#);
    let case = |name: &str| {
        format!(
            r#"<con:testCase name="{name}" {space}>
  <con:testStep type="request" name="Gọi {name}"><con:config><con:interface>I</con:interface><con:operation>ping</con:operation>
  <con:request name="r"><con:request>&lt;a/&gt;</con:request></con:request></con:config></con:testStep>
  <con:testStep type="restrequest" name="Thêm {name}"><con:config service="R" resourcePath="/sach/{{ma}}" methodName="Thêm">
  <con:restRequest name="r"><con:endpoint>http://a.test</con:endpoint></con:restRequest></con:config></con:testStep>
</con:testCase>"#
        )
    };
    let (first, second) = (case("Một"), case("Hai"));
    let files = testing::Files::new(&[
        ("settings.xml", root.leak()),
        ("I/settings.xml", soap.leak()),
        ("I/ping.xml", ping.leak()),
        ("R/settings.xml", rest.leak()),
        ("R/sach.xml", books.leak()),
        ("Bo/settings.xml", suite.leak()),
        ("Bo/Hai.xml", second.leak()),
        ("Bo/Mot.xml", first.leak()),
        ("Bo/element.order", "Mot.xml\nHai.xml\n"),
        (
            "Bo/Tai.xml",
            r#"<con:loadTest name="Tải" xmlns:con="http://eviware.com/soapui/config"/>"#,
        ),
    ]);
    let bundle = files.read("settings.xml", "settings.xml").unwrap();
    let collection = &bundle.collections[0];
    assert_eq!(names(find(collection, &["Bộ"])), ["Một", "Hai"]);
    let call = request(&bundle, &["Bộ", "Một", "Gọi Một"]);
    let action = call.headers[0].value.as_deref().unwrap();
    assert!(action.contains("urn:ping"), "{action}");
    // The method of a REST step is in the resource file.
    let step = request(&bundle, &["Bộ", "Một", "Thêm Một"]);
    assert_eq!(step.method, "POST", "{}", notes(&bundle));
    assert_eq!(step.path_params[0].value.as_deref(), Some("7"));
    // The sample requests of the interfaces must be there too.
    request(&bundle, &["Interface", "I", "ping"]);
    request(&bundle, &["Interface", "R", "Sách", "Thêm"]);
    assert!(
        notes(&bundle).contains("load test entries not converted: 1"),
        "{}",
        notes(&bundle)
    );
}

#[test]
fn broken_and_protected_projects_say_why() {
    let cut = &PROJECT[..PROJECT.len() / 2];
    let error = testing::read("a.xml", cut.as_bytes()).unwrap_err();
    assert!(
        error.at.is_some() && error.message.contains("never closed"),
        "{error:?}"
    );
    let locked = r#"<con:soapui-project name="x" xmlns:con="http://eviware.com/soapui/config"><con:encryptedContent>abc</con:encryptedContent></con:soapui-project>"#;
    let error = testing::read("a.xml", locked.as_bytes()).unwrap_err();
    assert!(error.message.contains("password"), "{error:?}");
}
