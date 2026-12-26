//! Test plan viết theo những cách ít gặp hơn mà JMeter vẫn chạy được.

use s1post_testkit::{Reply, Server};

use crate::{legacy::run_tests::run, testing};

fn plan(variables: &str, group: &str, inside: &str) -> String {
    format!(
        r#"<jmeterTestPlan><hashTree><TestPlan testname="P"><elementProp name="TestPlan.user_defined_variables"><collectionProp name="Arguments.arguments">{variables}</collectionProp></elementProp></TestPlan><hashTree>
<ThreadGroup testname="G">{group}</ThreadGroup><hashTree>{inside}</hashTree></hashTree></hashTree></jmeterTestPlan>"#
    )
}

fn sampler(name: &str, path: &str, inside: &str) -> String {
    format!(
        r#"<HTTPSamplerProxy testname="{name}"><stringProp name="HTTPSampler.domain">a.test</stringProp>
<stringProp name="HTTPSampler.path">{path}</stringProp></HTTPSamplerProxy><hashTree>{inside}</hashTree>"#
    )
}

/// Extractor đặt ở Thread Group áp cho mọi request, kể cả request không trả về JSON.
#[tokio::test]
async fn an_extractor_for_the_whole_group_ignores_answers_it_cannot_read() {
    let extractor = r#"<JSONPostProcessor testname="Lấy"><stringProp name="JSONPostProcessor.referenceNames">ma;ds</stringProp>
<stringProp name="JSONPostProcessor.jsonPathExprs">$.id;$.list[*]</stringProp><stringProp name="JSONPostProcessor.match_numbers">1;-1</stringProp>
<stringProp name="JSONPostProcessor.defaultValues">không;không</stringProp></JSONPostProcessor><hashTree/>"#;
    let inside = extractor.to_owned()
        + &sampler("Trang", "/trang", "")
        + &sampler("Mã", "/ma?truoc=${ma}", "")
        + &sampler("Cuối", "/cuoi/${ma}", "");
    let bundle = testing::read("p.jmx", plan("", "", &inside).as_bytes()).unwrap();
    let server = Server::start();
    server.reply(
        "/trang",
        Reply::new(200).body("<html>không phải JSON</html>"),
    );
    server.reply("/ma", Reply::new(200).body(r#"{"id":7,"list":[1,2]}"#));
    server.reply("/cuoi/7", Reply::new(200));
    let ran = run(bundle.collections[0].clone(), &server, vec![]).await;
    assert_eq!(ran.errors, Vec::<String>::new());
    let targets: Vec<String> = server
        .requests()
        .iter()
        .map(|one| one.target().to_owned())
        .collect();
    assert_eq!(targets, ["/trang", "/ma?truoc=kh%C3%B4ng", "/cuoi/7"]);
}

/// Tài khoản viết trong địa chỉ thành xác thực của request.
#[test]
fn a_login_inside_the_address_becomes_basic_auth() {
    let inside = sampler("A", "http://an:Kín-1a2b@b.test/a", "");
    let bundle = testing::read("p.jmx", plan("", "", &inside).as_bytes()).unwrap();
    let text = format!("{:?}", bundle.collections[0].children);
    assert!(
        text.contains("basic") && text.contains("{{password}}"),
        "{text}"
    );
}
