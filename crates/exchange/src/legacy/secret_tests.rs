//! Passwords and tokens written in hard-to-see places of old files must still end up only in secret variables.

use s1post_store::Doc;

use crate::{Bundle, testing};

const SECRET: &str = "Kín-1";

fn soapui(steps: &str) -> Bundle {
    let text = format!(
        r#"<con:soapui-project name="P" xmlns:con="http://eviware.com/soapui/config">
<con:testSuite name="S"><con:testCase name="C">{steps}</con:testCase></con:testSuite>
</con:soapui-project>"#
    );
    testing::read("p.xml", text.as_bytes()).unwrap()
}

fn post(media: &str, body: &str) -> String {
    format!(
        r#"<con:testStep type="httprequest" name="Gọi"><con:config method="POST" mediaType="{media}">
<con:endpoint>http://a.test/a</con:endpoint><con:request><![CDATA[{body}]]></con:request></con:config></con:testStep>"#
    )
}

fn jmeter(inside: &str) -> Bundle {
    let text = format!(
        r#"<jmeterTestPlan><hashTree><TestPlan testname="P"/><hashTree>
<ThreadGroup testclass="ThreadGroup" testname="G"/><hashTree>{inside}</hashTree></hashTree></hashTree></jmeterTestPlan>"#
    );
    testing::read("p.jmx", text.as_bytes()).unwrap()
}

fn sampler(path: &str, props: &str, inside: &str) -> String {
    format!(
        r#"<HTTPSamplerProxy testname="Gọi"><stringProp name="HTTPSampler.domain">a.test</stringProp>
<stringProp name="HTTPSampler.path">{path}</stringProp>{props}</HTTPSamplerProxy><hashTree>{inside}</hashTree>"#
    )
}

/// All text that will be written to files: the collection without secret values, data files and notes.
fn written(bundle: &Bundle) -> String {
    let mut collection = bundle.collections[0].clone();
    if let Doc::Collection(doc) = std::sync::Arc::make_mut(&mut collection.doc) {
        for one in doc.variables.iter_mut().filter(|one| one.secret) {
            one.value = None;
        }
    }
    format!("{collection:?}{:?}{:?}", bundle.files, bundle.notes)
}

fn assert_hidden(what: &str, bundle: &Bundle, failed: &mut Vec<String>) {
    let text = written(bundle);
    if let Some(at) = text.find(SECRET) {
        let start = text.floor_char_boundary(at.saturating_sub(60));
        failed.push(format!("{what}: {}", &text[start..at]));
    }
}

#[test]
fn secrets_in_a_soapui_project_never_stay_in_plain_text() {
    let mut failed = vec![];
    for (what, media, body) in [
        (
            "JSON with an unquoted variable",
            "application/json",
            r#"{"id": ${ma}, "password": "Kín-1"}"#,
        ),
        (
            "broken JSON",
            "application/json",
            r#"{"password" : "Kín-1",}"#,
        ),
        (
            "array inside JSON",
            "application/json",
            r#"{"x": {"password": ["cũ", "Kín-1"]}, "pin_password": 7}"#,
        ),
        (
            "URL-encoded form",
            "application/x-www-form-urlencoded",
            "user=an&password=Kín-1&x=1",
        ),
        (
            "XML attribute",
            "text/xml",
            r#"<login user="an" password="Kín-1"/>"#,
        ),
        (
            "XML text across lines",
            "text/xml",
            "<a>\n<password\n type='x'>\nKín-1\n</password></a>",
        ),
    ] {
        assert_hidden(what, &soapui(&post(media, body)), &mut failed);
    }
    let nested = r#"<con:testStep type="httprequest" name="Gọi"><con:config method="POST" mediaType="text/xml">
<con:endpoint>http://a.test/a</con:endpoint><con:request>&lt;a>&lt;password>&lt;![CDATA[Kín-1]]&gt;&lt;/password>&lt;/a></con:request></con:config></con:testStep>"#;
    assert_hidden("CDATA", &soapui(nested), &mut failed);
    let nested = r#"<con:testStep type="httprequest" name="Gọi"><con:config method="POST" mediaType="text/xml">
<con:endpoint>http://a.test/a</con:endpoint><con:request>&lt;a>&lt;![CDATA[&lt;password>Kín-1&lt;/password>&lt;b/>]]&gt;&lt;/a></con:request></con:config></con:testStep>"#;
    assert_hidden("XML inside CDATA", &soapui(nested), &mut failed);
    let url = r#"<con:testStep type="httprequest" name="Gọi"><con:config method="GET">
<con:endpoint>http://a.test/a?api_key=Kín-1&amp;x=1</con:endpoint></con:config></con:testStep>"#;
    assert_hidden("address", &soapui(url), &mut failed);
    let url = r#"<con:testStep type="httprequest" name="Gọi"><con:config method="GET">
<con:endpoint>http://an:Kín-1@a.test/a</con:endpoint></con:config></con:testStep>"#;
    assert_hidden("password in the address", &soapui(url), &mut failed);
    let groovy = r#"<con:testStep type="groovy" name="Ký"><con:config><script>def password = "Kín-1"
def sql = Sql.newInstance(url, [user: 'an', password: 'Kín-1'])
request.setHeader("Authorization", "Bearer Kín-1")</script></con:config></con:testStep>"#;
    assert_hidden(
        "Groovy code",
        &soapui(&(groovy.to_owned() + &post("text/xml", "<a/>"))),
        &mut failed,
    );
    assert!(failed.is_empty(), "{failed:#?}");
}

#[test]
fn secrets_in_a_jmeter_plan_never_stay_in_plain_text() {
    let argument = |name: &str, value: &str| {
        format!(
            r#"<elementProp name="HTTPsampler.Arguments"><collectionProp name="Arguments.arguments"><elementProp name="x">
<stringProp name="Argument.name">{name}</stringProp><stringProp name="Argument.value">{value}</stringProp></elementProp></collectionProp></elementProp>"#
        )
    };
    let raw = r#"<boolProp name="HTTPSampler.postBodyRaw">true</boolProp><stringProp name="HTTPSampler.method">POST</stringProp>"#;
    let code = r#"<JSR223PreProcessor testname="Ký"><stringProp name="scriptLanguage">groovy</stringProp>
<stringProp name="script">def apiKey = 'Kín-1'; vars.put("token", "Kín-1")</stringProp></JSR223PreProcessor><hashTree/>"#;
    let js = r#"<JSR223PostProcessor testname="Đặt"><stringProp name="scriptLanguage">javascript</stringProp>
<stringProp name="script">vars.put("token", "Kín-1")</stringProp></JSR223PostProcessor><hashTree/>"#;
    let mut failed = vec![];
    for (what, inside) in [
        ("GET parameter", sampler("/a", &argument("api_key", SECRET), "")),
        ("parameter in the path", sampler("/a?token=Kín-1", "", "")),
        (
            "body with an unquoted variable",
            sampler("/a", &(raw.to_owned() + &argument("", r#"{"id":${x},"password":"Kín-1"}"#)), ""),
        ),
        ("Groovy code", sampler("/a", "", code)),
        ("JavaScript code", sampler("/a", "", js)),
        (
            "data file",
            r#"<Arguments testname="Biến"><collectionProp name="Arguments.arguments"><elementProp name="x"><stringProp name="Argument.name">password</stringProp>
<stringProp name="Argument.value">Kín-1</stringProp></elementProp></collectionProp></Arguments><hashTree/>"#.to_owned()
                + &sampler("/a", &argument("p", SECRET), ""),
        ),
    ] {
        assert_hidden(what, &jmeter(&inside), &mut failed);
    }
    assert!(failed.is_empty(), "{failed:#?}");
}
