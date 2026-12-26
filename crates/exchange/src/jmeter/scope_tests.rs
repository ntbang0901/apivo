//! Test plan viết theo những cách ít gặp hơn mà JMeter vẫn chạy được.

use crate::testing;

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
