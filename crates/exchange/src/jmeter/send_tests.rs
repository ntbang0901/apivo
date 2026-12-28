//! What JMeter does at run time that the converted requests and scripts must keep.

use s1post_store::{Doc, RequestDoc, Tree};
use s1post_testkit::{Reply, Server};

use crate::{Bundle, legacy::run_tests::run, testing};

/// A test plan with one Thread Group; `inside` are the elements in the group.
fn plan(loops: u32, inside: &str) -> String {
    format!(
        r#"<jmeterTestPlan><hashTree><TestPlan testname="P"/><hashTree>
<ThreadGroup testclass="ThreadGroup" testname="G"><stringProp name="ThreadGroup.num_threads">1</stringProp>
<elementProp name="ThreadGroup.main_controller"><stringProp name="LoopController.loops">{loops}</stringProp></elementProp></ThreadGroup>
<hashTree>{inside}</hashTree></hashTree></hashTree></jmeterTestPlan>"#
    )
}

fn sampler(name: &str, path: &str, props: &str, inside: &str) -> String {
    format!(
        r#"<HTTPSamplerProxy testclass="HTTPSamplerProxy" testname="{name}"><stringProp name="HTTPSampler.domain">a.test</stringProp>
<stringProp name="HTTPSampler.path">{path}</stringProp>{props}</HTTPSamplerProxy><hashTree>{inside}</hashTree>"#
    )
}

fn script(language: &str, code: &str) -> String {
    format!(
        r#"<JSR223PostProcessor testclass="JSR223PostProcessor" testname="Đoạn code"><stringProp name="scriptLanguage">{language}</stringProp>
<stringProp name="script">{code}</stringProp></JSR223PostProcessor><hashTree/>"#
    )
}

fn assert_code(code: &str) -> String {
    format!(
        r#"<ResponseAssertion testclass="ResponseAssertion" testname="Mã {code}"><collectionProp name="Asserion.test_strings">
<stringProp name="0">{code}</stringProp></collectionProp><stringProp name="Assertion.test_field">Assertion.response_code</stringProp>
<intProp name="Assertion.test_type">8</intProp><boolProp name="Assertion.assume_success">true</boolProp></ResponseAssertion><hashTree/>"#
    )
}

fn read(text: &str) -> Bundle {
    testing::read("p.jmx", text.as_bytes()).unwrap()
}

fn requests(tree: &Tree) -> Vec<&RequestDoc> {
    match tree.doc.as_ref() {
        Doc::Request(doc) => vec![doc],
        _ => tree.children.iter().flat_map(requests).collect(),
    }
}

fn notes(bundle: &Bundle) -> String {
    let lines = bundle.notes.iter();
    let lines: Vec<String> = lines
        .map(|one| format!("[{}] {}", one.place, one.text))
        .collect();
    lines.join("\n")
}

#[tokio::test]
async fn a_snippet_that_returns_early_or_is_broken_keeps_the_other_checks() {
    let early = script(
        "javascript",
        "vars.put('a','1'); return; vars.put('a','2');",
    );
    let broken = script("javascript", "var x = ;");
    let inside = early + &broken + &assert_code("200");
    let bundle = read(&plan(1, &sampler("Gọi", "/a", "", &inside)));
    assert!(
        notes(&bundle).contains("syntax error"),
        "{}",
        notes(&bundle)
    );
    let doc = requests(&bundle.collections[0])[0];
    assert!(doc.description.contains("var x = ;"), "{}", doc.description);
    let server = Server::start();
    server.reply("/a", Reply::new(200));
    let ran = run(bundle.collections[0].clone(), &server, vec![]).await;
    assert_eq!(ran.errors, Vec::<String>::new());
    assert_eq!(ran.tests, ["+Mã 200"]);
}

#[test]
fn redirect_and_timeout_settings_come_along() {
    let off = r#"<boolProp name="HTTPSampler.follow_redirects">false</boolProp><boolProp name="HTTPSampler.auto_redirects">false</boolProp>
<stringProp name="HTTPSampler.response_timeout">2500</stringProp>"#;
    let on = r#"<boolProp name="HTTPSampler.follow_redirects">true</boolProp>"#;
    let inside = sampler("Không theo", "/a", off, "") + &sampler("Theo", "/b", on, "");
    let bundle = read(&plan(1, &inside));
    let all = requests(&bundle.collections[0]);
    assert_eq!(all[0].settings.follow_redirects, Some(false));
    assert_eq!(all[0].settings.timeout_ms, Some(2500));
    assert_eq!(all[1].settings, Default::default());
}

fn csv_plan(loops: u32, stops: bool) -> Bundle {
    let data = format!(
        r#"<CSVDataSet testclass="CSVDataSet" testname="D"><stringProp name="filename">d.csv</stringProp>
<stringProp name="variableNames">ma</stringProp><boolProp name="recycle">{}</boolProp>
<boolProp name="stopThread">{stops}</boolProp></CSVDataSet><hashTree/>"#,
        !stops
    );
    let text = plan(loops, &(data + &sampler("Gọi", "/a", "", "")));
    testing::Files::new(&[("p.jmx", text.leak()), ("d.csv", "1\n2\n")])
        .read("p.jmx", "p.jmx")
        .unwrap()
}

#[test]
fn the_suggested_run_reads_the_data_the_way_jmeter_does() {
    let again = csv_plan(5, false);
    assert_eq!(again.files[0].text, "ma\n1\n2\n");
    assert_eq!(again.files[1].text, "ma\n1\n2\n1\n2\n1\n");
    let Doc::Collection(doc) = again.collections[0].doc.as_ref() else {
        panic!("expected a collection");
    };
    let suggested = doc
        .runs
        .iter()
        .find(|run| run.iterations == Some(5))
        .unwrap();
    assert_eq!(suggested.data, again.files[1].path);
    assert!(notes(&again).contains("starts over"), "{}", notes(&again));
    let once = csv_plan(5, true);
    assert_eq!(once.files[0].text, "ma\n1\n2\n");
    let Doc::Collection(doc) = once.collections[0].doc.as_ref() else {
        panic!("expected a collection");
    };
    let iterations: Vec<Option<u32>> = doc.runs.iter().map(|run| run.iterations).collect();
    assert!(
        iterations.contains(&Some(2)) && !iterations.contains(&Some(5)),
        "{iterations:?}"
    );
}

#[test]
fn a_client_certificate_setting_is_not_dropped_in_silence() {
    let keys = r#"<KeystoreConfig testclass="KeystoreConfig" testname="Chứng chỉ"/><hashTree/>"#;
    let bundle = read(&plan(1, &(keys.to_owned() + &sampler("Gọi", "/a", "", ""))));
    assert!(
        notes(&bundle).contains("client certificate"),
        "{}",
        notes(&bundle)
    );
}

/// A password written in a script is hidden, but the script still sets the real value.
#[tokio::test]
async fn a_token_written_in_a_script_is_hidden_and_still_sent() {
    let first = script("javascript", "vars.put('token', 'Kín-1a2b');");
    let inside = sampler("Đặt", "/a", "", &first) + &sampler("Dùng", "/b?t=${token}", "", "");
    let bundle = read(&plan(1, &inside));
    let code = &requests(&bundle.collections[0])[0].scripts.after_response;
    assert!(!code.contains("Kín-1a2b"), "{code}");
    let server = Server::start();
    server.reply("/a", Reply::new(200));
    server.reply("/b", Reply::new(200));
    let ran = run(bundle.collections[0].clone(), &server, vec![]).await;
    assert_eq!(ran.errors, Vec::<String>::new());
    assert_eq!(server.requests()[1].target(), "/b?t=K%C3%ADn-1a2b");
}
