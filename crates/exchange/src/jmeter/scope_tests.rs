//! Test plans written in less common ways that JMeter still runs.

use s1post_testkit::{Reply, Server};

use super::load_plans;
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

/// An extractor placed on the Thread Group applies to every request, including ones that return no JSON.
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

/// A Java date pattern with quoted text, and `/1000` which means converting to seconds.
#[tokio::test]
async fn times_are_written_the_way_java_formats_them() {
    let inside = sampler(
        "A",
        "/a?iso=${__time(yyyy-MM-dd'T'HH:mm:ss'Z',)}&amp;giay=${__time(/1000,)}&amp;thu=${__time(EEE d MMM,)}",
        "",
    );
    let bundle = testing::read("p.jmx", plan("", "", &inside).as_bytes()).unwrap();
    let server = Server::start();
    server.reply("/a", Reply::new(200));
    let ran = run(bundle.collections[0].clone(), &server, vec![]).await;
    assert_eq!(ran.errors, Vec::<String>::new());
    let sent = server.requests()[0].target().to_owned();
    let value = |name: &str| {
        let found = sent
            .split(['?', '&'])
            .find_map(|pair| pair.strip_prefix(name));
        found.unwrap_or_else(|| panic!("{sent}")).to_owned()
    };
    let iso = value("iso=");
    assert_eq!(iso.len(), "2026-01-01T09:30:00Z".len(), "{iso}");
    assert!(iso.ends_with('Z') && iso.as_bytes()[10] == b'T', "{iso}");
    let seconds: u64 = value("giay=").parse().unwrap();
    assert!(
        (1_700_000_000..10_000_000_000).contains(&seconds),
        "{seconds}"
    );
    let day = value("thu=");
    assert!(day.starts_with(|c: char| c.is_ascii_uppercase()), "{day}");
}

/// A function that takes a variable name lets later requests reuse exactly that value.
#[tokio::test]
async fn a_function_result_with_a_name_is_kept_for_later_requests() {
    let inside = sampler(
        "A",
        "/a?x=${__Random(1000,999999,so)}&amp;amp;t=${__time(/1000,luc)}",
        "",
    ) + &sampler("B", "/a?x=${so}&amp;amp;t=${luc}", "");
    let bundle = testing::read("p.jmx", plan("", "", &inside).as_bytes()).unwrap();
    let server = Server::start();
    server.reply("/a", Reply::new(200));
    server.reply("/a", Reply::new(200));
    let ran = run(bundle.collections[0].clone(), &server, vec![]).await;
    assert_eq!(ran.errors, Vec::<String>::new());
    let sent = server.requests();
    assert_eq!(sent[0].target(), sent[1].target());
    assert!(!sent[0].target().contains('{'), "{}", sent[0].target());
}

/// User and iteration counts often sit in variables of the test plan.
#[test]
fn load_settings_written_as_variables_are_read() {
    let variable = |name: &str, value: &str| {
        format!(
            r#"<elementProp name="{name}"><stringProp name="Argument.name">{name}</stringProp><stringProp name="Argument.value">{value}</stringProp></elementProp>"#
        )
    };
    let group = r#"<stringProp name="ThreadGroup.num_threads">${so_nguoi}</stringProp>
<elementProp name="ThreadGroup.main_controller"><stringProp name="LoopController.loops">${so_vong}</stringProp></elementProp>"#;
    let known = variable("so_nguoi", "${__P(users,20)}") + &variable("so_vong", "3");
    let text = plan(&known, group, &sampler("A", "/a", ""));
    let load = load_plans(text.as_bytes()).unwrap().remove(0);
    assert_eq!((load.users, load.loops), (20, Some(3)));
    let bundle = testing::read("p.jmx", text.as_bytes()).unwrap();
    let notes = format!("{:?}", bundle.notes);
    assert!(notes.contains("users: 20, iterations each: 3"), "{notes}");

    let text = plan("", group, &sampler("A", "/a", ""));
    let bundle = testing::read("p.jmx", text.as_bytes()).unwrap();
    let notes = format!("{:?}", bundle.notes);
    assert!(!notes.contains("users: 1,"), "{notes}");
    assert!(notes.contains("${so_nguoi}"), "{notes}");
}

/// Credentials written in the address become the request's auth.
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

#[test]
fn groups_run_in_order_even_when_they_share_a_name() {
    let group = |kind: &str, name: &str| {
        format!(
            r#"<{kind} testname="Nhóm"/><hashTree>{}</hashTree>"#,
            sampler(name, "/a", "")
        )
    };
    let groups = group("PostThreadGroup", "Dọn")
        + &group("ThreadGroup", "Chính")
        + &group("SetupThreadGroup", "Chuẩn bị");
    let text = format!(
        r#"<jmeterTestPlan><hashTree><TestPlan testname="P"/><hashTree>{groups}</hashTree></hashTree></jmeterTestPlan>"#
    );
    let bundle = testing::read("p.jmx", text.as_bytes()).unwrap();
    let names: Vec<&str> = bundle.collections[0]
        .children
        .iter()
        .map(|group| group.children[0].doc.name())
        .collect();
    assert_eq!(names, ["Chuẩn bị", "Chính", "Dọn"]);
}

/// The reason nothing is imported is the sampler type, not a loop or condition around it.
#[test]
fn a_plan_without_http_says_which_sampler_it_uses() {
    let inside = r#"<LoopController testname="Lặp"><stringProp name="LoopController.loops">5</stringProp></LoopController>
<hashTree><IfController testname="Nếu"/><hashTree><JDBCSampler testname="Câu SQL"/><hashTree/></hashTree></hashTree>"#;
    let error = testing::read("p.jmx", plan("", "", inside).as_bytes()).unwrap_err();
    assert!(error.message.contains("JDBCSampler"), "{}", error.message);
}

/// JMeter's default group leaves no note to read.
#[test]
fn a_group_that_runs_once_needs_no_note() {
    let group = r#"<stringProp name="ThreadGroup.num_threads">1</stringProp><stringProp name="ThreadGroup.ramp_time">1</stringProp>
<elementProp name="ThreadGroup.main_controller"><stringProp name="LoopController.loops">1</stringProp></elementProp>"#;
    let text = plan("", group, &sampler("A", "/a", ""));
    let bundle = testing::read("p.jmx", text.as_bytes()).unwrap();
    assert_eq!(bundle.notes, vec![]);
}
