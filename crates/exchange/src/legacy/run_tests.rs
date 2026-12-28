//! Translated scripts must really run in the runner.

use std::sync::{Arc, Mutex};

use s1post_core::Scope;
use s1post_runner::{Event, FileAccess, Listener, RunOptions, Runner, RunnerConfig};
use s1post_script::TestStatus;
use s1post_store::{Doc, Tree, collection_to_model};
use s1post_testkit::{Reply, Server};

use crate::testing;

#[derive(Default)]
struct Recorder(Mutex<Vec<Event>>);

impl Listener for Recorder {
    fn on(&self, event: &Event) {
        self.0.lock().unwrap().push(event.clone());
    }
}

pub(crate) struct Ran {
    /// `+name` is a passed test, `-name: reason` a failed one.
    pub tests: Vec<String>,
    pub errors: Vec<String>,
}

/// Run the whole collection with every `baseUrl…` variable pointing at the test server.
pub(crate) async fn run(mut tree: Tree, server: &Server, rows: Vec<Scope>) -> Ran {
    if let Doc::Collection(doc) = Arc::make_mut(&mut tree.doc) {
        for variable in &mut doc.variables {
            if variable.name.starts_with("baseUrl") {
                variable.value = Some(server.url("").into());
            }
        }
    }
    let recorder = Arc::new(Recorder::default());
    let runner = Runner::new(RunnerConfig::new(FileAccess::new(std::env::temp_dir()))).unwrap();
    let options = RunOptions {
        data: rows.into(),
        ..RunOptions::default()
    };
    runner
        .run(&collection_to_model(&tree), options, recorder.clone())
        .await
        .unwrap();
    let mut ran = Ran {
        tests: vec![],
        errors: vec![],
    };
    for event in recorder.0.lock().unwrap().iter() {
        let Event::ItemFinished(report) = event else {
            continue;
        };
        for test in &report.tests {
            let name = &test.result.name;
            ran.tests.push(match &test.result.status {
                TestStatus::Failed(error) => format!("-{name}: {error:?}"),
                _ => format!("+{name}"),
            });
        }
        let failures = report.script_errors.iter();
        ran.errors
            .extend(failures.map(|failure| format!("{}: {}", failure.owner, failure.error)));
    }
    ran
}

#[tokio::test]
async fn a_soapui_suite_passes_from_start_to_end() {
    let project = include_str!("../../tests/fixtures/soapui/shop-soapui-project.xml");
    let bundle = testing::read("a.xml", project.as_bytes()).unwrap();
    let collection = &bundle.collections[0];
    let suite = collection.children[0].clone();
    let mut only = collection.clone();
    only.children = vec![suite];
    let server = Server::start();
    let envelope = "<s:Envelope xmlns:s='http://schemas.xmlsoap.org/soap/envelope/'><s:Body>\
        <a:loginResponse xmlns:a='urn:shop'><a:token>phiên-7</a:token></a:loginResponse></s:Body></s:Envelope>";
    server.reply("/soap", Reply::new(200).body(envelope));
    server.reply(
        "/api/orders",
        Reply::new(200).body(r#"{"status":"mới","orderId":99}"#),
    );
    server.reply("/api/orders/99", Reply::new(200).body("{}"));
    let row: Scope = [("sku", "A-1"), ("qty", "2")].into_iter().collect();
    let ran = run(only, &server, vec![row]).await;
    assert_eq!(ran.errors, Vec::<String>::new());
    assert_eq!(
        ran.tests,
        [
            "+Status code is 200",
            "+No SOAP Fault",
            "+Has text \"loginResponse\"",
            "+$.status is mới"
        ]
    );
    let sent = server.requests();
    let body = String::from_utf8_lossy(&sent[1].body);
    assert!(body.contains("\"token\": \"phiên-7\""), "{body}");
    assert_eq!(sent[2].target(), "/api/orders/99?lang=vi");
}

#[tokio::test]
async fn every_helper_runs_in_the_sandbox() {
    use s1post_store::{CollectionDoc, RequestDoc, Scripts};

    use super::{paths, script::Script};

    let mut script = Script::default();
    let checks = [
        ("//b:item[@id='2']/name", "Hai"),
        ("count(//item)", "2"),
        ("count(//item) > 1", "true"),
        ("//total >= 3.5", "true"),
        ("//item[2]/@id", "2"),
        ("exists(//item[name/text()='Một'])", "true"),
        ("//name[text()='Hai']", "Hai"),
        ("//total = 3.5", "true"),
    ];
    for (path, expected) in checks {
        let found = paths::xpath(path).unwrap();
        let value = script.xpath("pm.response.text()", &found);
        script.test(
            path,
            &format!("pm.expect(String({value})).to.eql('{expected}');"),
        );
    }
    let found = paths::xpath("//item[1]").unwrap();
    let wanted = "<x:item xmlns:x='u'>\n  <x:name>Một</x:name>\n</x:item>";
    let (value, wanted) = script.xml_shapes("pm.response.text()", &found, wanted);
    script.test("đoạn XML", &format!("pm.expect({value}).to.eql({wanted});"));
    for (path, expected) in [
        ("$.a[?(@.k=='y')].v", "2"),
        ("$..v", "1"),
        ("$.a[-1].k", "y"),
        ("$['khóa có dấu cách'].x", "ok"),
    ] {
        let steps = paths::json_path(path).unwrap();
        let value = script.json_value("JSON.parse(pm.variables.get('doc'))", &steps);
        let value = script.as_text(&value);
        script.test(path, &format!("pm.expect({value}).to.eql('{expected}');"));
    }
    let doc = RequestDoc {
        name: "A".into(),
        url: "{{baseUrl}}/x".into(),
        scripts: Scripts {
            before_request: r#"pm.variables.set('doc', JSON.stringify({ a: [{ k: 'x', v: 1 }, { k: 'y', v: 2 }], 'khóa có dấu cách': { x: 'ok' } }));"#.into(),
            after_response: script.finish(),
        },
        ..RequestDoc::default()
    };
    let tree = Tree {
        children: vec![Tree::leaf(Doc::Request(Box::new(doc)))],
        ..Tree::leaf(Doc::Collection(CollectionDoc {
            name: "C".into(),
            variables: vec![s1post_store::VariableDoc::new("baseUrl", "")],
            ..CollectionDoc::default()
        }))
    };
    let server = Server::start();
    server.reply(
        "/x",
        Reply::new(200).body(
            "<r xmlns:b='u'><b:item id='1'><b:name>Một</b:name></b:item><item id='2'><name>Hai</name></item><total>3.5</total></r>",
        ),
    );
    let ran = run(tree, &server, vec![]).await;
    assert_eq!(ran.errors, Vec::<String>::new());
    let failed: Vec<&String> = ran
        .tests
        .iter()
        .filter(|test| test.starts_with('-'))
        .collect();
    assert!(failed.is_empty(), "{failed:#?}");
    assert_eq!(ran.tests.len(), 13);
}
