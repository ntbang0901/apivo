//! Project viết theo những cách SoapUI vẫn chạy được mà dễ chuyển sai.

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

/// SoapUI tìm bằng biểu thức của Java với dấu chấm khớp cả xuống dòng, và hay có cờ viết ở đầu.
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

