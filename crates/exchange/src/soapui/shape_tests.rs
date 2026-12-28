//! Projects written in ways SoapUI still runs but that are easy to convert wrongly.

use s1post_store::{Doc, RequestDoc, Tree};
use s1post_testkit::{Reply, Server};

use crate::{Bundle, legacy::run_tests::run, testing};

fn project(extra: &str, steps: &str) -> Bundle {
    suites(
        extra,
        &format!(r#"<con:testCase name="C">{steps}</con:testCase>"#),
    )
}

fn suites(extra: &str, cases: &str) -> Bundle {
    let text = format!(
        r#"<con:soapui-project name="P" xmlns:con="http://eviware.com/soapui/config">{extra}
<con:testSuite name="S">{cases}</con:testSuite></con:soapui-project>"#
    );
    testing::read("p.xml", text.as_bytes()).unwrap()
}

fn requests(tree: &Tree) -> Vec<&RequestDoc> {
    match tree.doc.as_ref() {
        Doc::Request(doc) => vec![doc],
        _ => tree.children.iter().flat_map(requests).collect(),
    }
}

fn get(name: &str, path: &str, inside: &str) -> String {
    format!(
        r#"<con:testStep type="httprequest" name="{name}"><con:config method="GET">
<con:endpoint>http://a.test{path}</con:endpoint>{inside}</con:config></con:testStep>"#
    )
}

fn check(kind: &str, configuration: &str) -> String {
    format!(
        r#"<con:assertion type="{kind}"><con:configuration>{configuration}</con:configuration></con:assertion>"#
    )
}

/// SoapUI searches with a Java expression whose dot also matches line breaks, often with flags at the start.
#[tokio::test]
async fn java_patterns_keep_their_meaning() {
    let regex = |kind: &str, token: &str| {
        check(
            kind,
            &format!("<token>{token}</token><useRegEx>true</useRegEx>"),
        )
    };
    let checks = [
        regex("Simple Contains", "(?s).*mở.*đóng.*"),
        regex("Simple Contains", "mở.*đóng"),
        regex("Simple Contains", "(?i)MỞ"),
        regex("Simple NotContains", "(?i)không có"),
        check(
            "HTTP Header Equals",
            "<Header>X-Kho</Header><Value>(?i)h.*i</Value><useRegEx>true</useRegEx>",
        ),
    ];
    let bundle = project("", &get("A", "/a", &checks.concat()));
    let server = Server::start();
    server.reply(
        "/a",
        Reply::new(200)
            .header("X-Kho", "Ha Noi")
            .body("mở\ngiữa\nđóng"),
    );
    let ran = run(bundle.collections[0].clone(), &server, vec![]).await;
    let failed: Vec<&String> = ran
        .tests
        .iter()
        .filter(|one| one.starts_with('-'))
        .collect();
    assert!(failed.is_empty(), "{failed:#?}");
    assert_eq!(ran.tests.len(), 5);
}

#[tokio::test]
async fn status_codes_and_limits_may_come_from_properties() {
    let properties = "<con:properties><con:property><con:name>ma</con:name><con:value>200,201</con:value></con:property>\
        <con:property><con:name>cham</con:name><con:value>60000</con:value></con:property></con:properties>";
    let checks = [
        check(
            "Valid HTTP Status Codes",
            "<codes>${#Project#ma}, 204</codes>",
        ),
        check("Invalid HTTP Status Codes", "<codes>${#Project#ma}</codes>"),
        check("Response SLA", "<SLA>${#Project#cham}</SLA>"),
    ];
    let bundle = project(properties, &get("A", "/a", &checks.concat()));
    let server = Server::start();
    server.reply("/a", Reply::new(201));
    let ran = run(bundle.collections[0].clone(), &server, vec![]).await;
    let passed: Vec<bool> = ran.tests.iter().map(|one| one.starts_with('+')).collect();
    assert_eq!(passed, [true, false, true], "{:?}", ran.tests);
}

const REST: &str = r#"<con:interface name="R" type="rest"><con:endpoints><con:endpoint>http://a.test</con:endpoint></con:endpoints>
<con:resource name="Đơn" path="/don/{ma}.json/{tu}-{den}"><con:parameters>
<con:parameter><con:name>ma</con:name><con:value>7</con:value><con:style>TEMPLATE</con:style></con:parameter>
<con:parameter><con:name>tu</con:name><con:value>1</con:value><con:style>TEMPLATE</con:style></con:parameter>
<con:parameter><con:name>den</con:name><con:value>9</con:value><con:style>TEMPLATE</con:style></con:parameter>
<con:parameter><con:name>phien</con:name><con:value>x1</con:value><con:style>MATRIX</con:style></con:parameter>
</con:parameters><con:method name="Gửi" method="POST"><con:request name="1" mediaType="{media}" postQueryString="true">
<con:parameters><con:entry key="ten" value="An &amp; Bình"/></con:parameters></con:request></con:method></con:resource></con:interface>"#;

#[tokio::test]
async fn templates_inside_a_segment_and_matrix_parameters_reach_the_server() {
    for (media, expected) in [
        (
            "application/x-www-form-urlencoded",
            "ten=An%20%26%20B%C3%ACnh",
        ),
        ("multipart/form-data", "An & Bình"),
    ] {
        let bundle = suites(&REST.replace("{media}", media), "");
        let server = Server::start();
        server.reply("/don/7.json/1-9;phien=x1", Reply::new(200));
        run(bundle.collections[0].clone(), &server, vec![]).await;
        let sent = server.requests();
        assert_eq!(sent[0].target(), "/don/7.json/1-9;phien=x1", "{media}");
        let body = sent[0].text().replace('+', "%20");
        assert!(body.contains(expected), "{media}: {body}");
    }
}

/// Several items with the same name are still several items, each with its own ID.
#[test]
fn repeated_names_do_not_share_an_id() {
    fn ids(tree: &Tree, into: &mut Vec<String>) {
        into.push(tree.id.clone());
        tree.children.iter().for_each(|child| ids(child, into));
    }
    let steps = get("A", "/a", "") + &get("A", "/b", "");
    let case = format!(r#"<con:testCase name="C">{steps}</con:testCase>"#);
    let again = format!(r#"</con:testSuite><con:testSuite name="S">{case}"#);
    let bundle = suites("", &(case.clone() + &case + &again));
    let mut all = vec![];
    ids(&bundle.collections[0], &mut all);
    let count = all.len();
    all.sort();
    all.dedup();
    assert_eq!(all.len(), count);
    assert_eq!(requests(&bundle.collections[0]).len(), 6);
}

/// Credentials written in the address become the request's auth.
#[test]
fn a_login_inside_the_address_becomes_basic_auth() {
    let steps = r#"<con:testStep type="httprequest" name="A"><con:config method="GET">
<con:endpoint>http://an:K%C3%ADn-1a2b@a.test/a</con:endpoint></con:config></con:testStep>"#;
    let bundle = project("", steps);
    let text = format!("{:?}", bundle.collections[0]);
    assert!(
        text.contains("basic") && text.contains("Kín-1a2b"),
        "{text}"
    );
}
