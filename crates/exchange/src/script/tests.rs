//! Every translation table is run for real with the engine, not only compared as text.

use std::sync::{Arc, Mutex};

use s1post_runner::{Event, FileAccess, Listener, RunOptions, Runner, RunnerConfig};
use s1post_script::TestStatus;
use s1post_store::{CollectionDoc, RequestDoc, Scripts, VariableDoc, collection_to_model};
use s1post_testkit::{Reply, Server};
use serde_json::json;

use super::*;
use crate::foreign;

#[derive(Default)]
struct Seen(Mutex<Vec<Event>>);

impl Listener for Seen {
    fn on(&self, event: &Event) {
        self.0.lock().unwrap().push(event.clone());
    }
}

struct Ran {
    server: Server,
    /// `+` passed, `-` failed.
    tests: Vec<String>,
    errors: Vec<String>,
}

/// Translate the scripts of two requests and run them against a real server. The second request sends `{{token}}`.
async fn run(dialect: Dialect, before: &str, after: &str, next: &str) -> Ran {
    let server = Server::start();
    server.reply(
        "/a",
        Reply::json(&json!({ "token": "abc", "list": [1, 2], "user": { "name": "Lan" } })),
    );
    let translated = |source: &str| {
        let done = translate(source, dialect);
        assert_eq!(done.left, [], "{}", done.code);
        done.code
    };
    let request = |name: &str, path: &str, scripts: Scripts| {
        let mut doc = RequestDoc {
            scripts,
            ..foreign::request_to(name, "POST", &format!("{{{{host}}}}{path}"))
        };
        doc.headers = vec![s1post_store::Field::new("X-Token", "{{token}}")];
        doc.body.kind = s1post_store::BodyKind::Json;
        doc.body.text = r#"{"n":1}"#.into();
        foreign::request(doc)
    };
    let tree = foreign::collection(
        CollectionDoc {
            name: "C".into(),
            variables: vec![
                VariableDoc::new("host", server.url("")),
                VariableDoc::new("token", "chưa có"),
            ],
            ..CollectionDoc::default()
        },
        vec![
            request(
                "Đăng nhập",
                "/a",
                Scripts {
                    before_request: translated(before),
                    after_response: translated(after),
                },
            ),
            request(
                "Sau",
                "/b",
                Scripts {
                    before_request: String::new(),
                    after_response: translated(next),
                },
            ),
        ],
    );
    let seen = Arc::new(Seen::default());
    let runner = Runner::new(RunnerConfig::new(FileAccess::new("."))).unwrap();
    runner
        .run(
            &collection_to_model(&tree),
            RunOptions::default(),
            seen.clone(),
        )
        .await
        .unwrap();
    let mut tests = vec![];
    let mut errors = vec![];
    for event in seen.0.lock().unwrap().iter() {
        match event {
            Event::ItemFinished(report) => {
                for test in &report.tests {
                    match &test.result.status {
                        TestStatus::Passed => tests.push(format!("+{}", test.result.name)),
                        TestStatus::Failed(why) => {
                            tests.push(format!("-{} {why:?}", test.result.name));
                        }
                        TestStatus::Skipped => {}
                    }
                }
                errors.extend(report.script_errors.iter().map(|one| format!("{one:?}")));
                errors.extend(report.warnings.clone());
            }
            Event::Warning { text, .. } => errors.push(text.clone()),
            _ => {}
        }
    }
    Ran {
        server,
        tests,
        errors,
    }
}

fn all_passed(ran: &Ran, count: usize) {
    assert!(ran.errors.is_empty(), "{:?}", ran.errors);
    let failed: Vec<_> = ran
        .tests
        .iter()
        .filter(|one| one.starts_with('-'))
        .collect();
    assert!(failed.is_empty(), "{failed:?}");
    assert_eq!(ran.tests.len(), count, "{:?}", ran.tests);
}

#[tokio::test(flavor = "multi_thread")]
async fn insomnia_scripts_run() {
    let ran = run(
        Dialect::Insomnia,
        "insomnia.environment.set('t', '1'); insomnia.baseEnvironment.set('base', 'b');
         insomnia.request.headers.add({ key: 'X-Pre', value: insomnia.variables.get('t') });",
        "insomnia.test('mã', () => insomnia.expect(insomnia.response.code).to.eql(200));
         insomnia.collectionVariables.set('token', insomnia.response.json().token);",
        "insomnia.test('nhớ', () => insomnia.expect(insomnia.baseEnvironment.get('base')).to.eql('b'));",
    )
    .await;
    all_passed(&ran, 2);
    let sent = ran.server.requests();
    assert_eq!(sent[0].header("X-Pre"), Some("1"));
    assert_eq!(sent[1].header("X-Token"), Some("abc"));
}

#[tokio::test(flavor = "multi_thread")]
async fn bruno_scripts_run() {
    let ran = run(
        Dialect::Bruno,
        "req.setHeader('X-Pre', req.getMethod());
         bru.setEnvVar('env', 'e'); bru.setGlobalEnvVar('g', 'gg');
         req.setUrl(req.getUrl() + '?q=1');
         const data = req.getBody(); data.n = 2; req.setBody(data);
         await bru.sleep(1);",
        "test('mã và body', function () {
           expect(res.status).to.equal(200);
           expect(res.getStatus()).to.equal(200);
           expect(res.body.token).to.equal('abc');
           expect(res.getBody().list[1]).to.equal(2);
           expect(res.body).to.have.property('user');
           expect(res.headers['content-type']).to.include('json');
           expect(res.getHeader('Content-Type')).to.include('json');
           expect(res.responseTime).to.be.a('number');
           expect(res.statusText).to.equal('OK');
         });
         bru.setVar('token', res.body.token);
         const body = res.getBody();
         bru.setCollectionVar('name', body.user.name);",
        "test('nhớ', () => {
           expect(bru.getVar('name')).to.equal('Lan');
           expect(bru.getCollectionVar('token')).to.equal('abc');
           expect(bru.getEnvVar('env')).to.equal('e');
           expect(bru.getGlobalEnvVar('g')).to.equal('gg');
           expect(bru.interpolate('{{name}}')).to.equal('Lan');
         });",
    )
    .await;
    all_passed(&ran, 2);
    let sent = ran.server.requests();
    assert_eq!(sent[0].header("X-Pre"), Some("POST"));
    assert!(sent[0].line.contains("/a?q=1"), "{}", sent[0].line);
    assert_eq!(sent[0].text(), r#"{"n":2}"#);
    assert_eq!(sent[1].header("X-Token"), Some("abc"));
}

#[tokio::test(flavor = "multi_thread")]
async fn hoppscotch_scripts_run() {
    let ran = run(
        Dialect::Hoppscotch,
        "pw.env.set('who', 'Lan'); hopp.request.setHeader('X-Pre', pw.env.resolve('<<who>>'));",
        "pw.test('mã', () => {
           pw.expect(pw.response.status).toBe(200);
           pw.expect(pw.response.status).toBeLevel2xx();
           pw.expect(pw.response.status).not.toBe(500);
           pw.expect(pw.response.body.token).toBeType('string');
           pw.expect(pw.response.body.list).toHaveLength(2);
           pw.expect(pw.response.body.user.name).toInclude('La');
           pw.expect(pw.response.headers.length).toBeType('number');
         });
         hopp.test('hopp', () => hopp.expect(hopp.response.body.asJSON().token).to.equal('abc'));
         pw.env.set('token', pw.response.body.token);",
        "pw.test('nhớ', () => pw.expect(pw.env.get('who')).toBe('Lan'));",
    )
    .await;
    all_passed(&ran, 3);
    let sent = ran.server.requests();
    assert_eq!(sent[0].header("X-Pre"), Some("Lan"));
    assert_eq!(sent[1].header("X-Token"), Some("abc"));
}

#[tokio::test(flavor = "multi_thread")]
async fn thunder_scripts_run() {
    let ran = run(
        Dialect::Thunder,
        "tc.setVar('a', '1', 'request'); tc.request.setHeader('X-Pre', tc.getVar('a') || tc.request.method);",
        "tc.test('mã', () => tc.response.status == 200);
         tc.test('chai', () => { expect(tc.response.json.token).to.equal('abc'); });
         tc.test('sẵn', tc.response.text.includes('abc'));
         tc.setVar('token', tc.response.json.token);
         tc.setVar('g', tc.response.getHeader('Content-Type'), 'global');",
        "tc.test('nhớ', () => tc.getVar('g').includes('json') && tc.replaceVars('{{token}}') === 'abc');",
    )
    .await;
    all_passed(&ran, 4);
    assert_eq!(ran.server.requests()[1].header("X-Token"), Some("abc"));
}

#[tokio::test(flavor = "multi_thread")]
async fn jetbrains_scripts_run() {
    let ran = run(
        Dialect::JetBrains,
        "request.variables.set('token', 'trước'); client.log(request.method, request.url.getRaw());",
        "client.test('mã', function () {
           client.assert(response.status === 200, 'mã sai');
           client.assert(response.contentType.mimeType === 'application/json');
           client.assert(response.headers.valueOf('content-type') !== null);
           client.assert(response.body.user.name === 'Lan');
         });
         client.global.set('token', response.body.token);",
        "client.test('nhớ', () => client.assert(client.global.get('token') === 'abc'));",
    )
    .await;
    all_passed(&ran, 2);
    assert_eq!(ran.server.requests()[0].header("X-Token"), Some("trước"));
}

fn code(source: &str, dialect: Dialect) -> String {
    translate(source, dialect).code
}

#[test]
fn strings_comments_and_the_users_own_names_are_left_alone() {
    let source = "// bru.setVar\nconst a = 'res.status' + `res.status ${res.status}`;";
    assert_eq!(
        code(source, Dialect::Bruno),
        "// bru.setVar\nconst a = 'res.status' + `res.status ${pm.response.code}`;"
    );
    for own in [
        "const res = make(); res.status;",
        "list.map(res => res.status);",
        "list.map((res, i) => { return res.status; });",
        "function show(res) { return res.status; }",
        "for (const res of list) { res.status; }",
        "const { res } = data; res.status;",
        "try {} catch (res) { res.status; }",
        "a.res.status; const o = { test() {} };",
        "let a = 1, res = a; res.status;",
    ] {
        assert_eq!(code(own, Dialect::Bruno), own);
    }
    // A name declared in a block only shadows inside that block.
    assert_eq!(
        code(
            "if (x) { const res = 1; res.status; } res.status;",
            Dialect::Bruno
        ),
        "if (x) { const res = 1; res.status; } pm.response.code;"
    );
}

#[test]
fn a_call_is_renamed_only_when_its_result_is_thrown_away() {
    for (from, to) in [
        (
            "await bru.runRequest('a');",
            "await pm.execution.runRequest('a');",
        ),
        (
            "if (x) await bru.runRequest('a');",
            "if (x) await pm.execution.runRequest('a');",
        ),
        (
            "x()\nbru.runRequest('a')",
            "x()\npm.execution.runRequest('a')",
        ),
    ] {
        assert_eq!(code(from, Dialect::Bruno), to);
    }
    for kept in [
        "const r = await bru.runRequest('a');",
        "(await bru.runRequest('a')).data;",
        "return bru.runRequest('a');",
        "send(await bru.runRequest('a'));",
        "await bru.runRequest('a').then(done);",
    ] {
        assert_eq!(code(kept, Dialect::Bruno), kept);
    }
}

#[test]
fn hoppscotch_names_with_a_counterpart_are_renamed() {
    for (from, to) in [
        ("hopp.response.responseTime", "pm.response.responseTime"),
        ("hopp.response.reason", "pm.response.status"),
        ("hopp.env.getRaw('a')", "pm.variables.get('a')"),
        ("hopp.request.variables.get('a')", "pm.variables.get('a')"),
        (
            "hopp.request.variables.set('a', '1')",
            "pm.variables.set('a', '1')",
        ),
    ] {
        let done = translate(from, Dialect::Hoppscotch);
        assert_eq!((done.code.as_str(), done.left), (to, vec![]));
    }
}

#[test]
fn an_import_statement_is_named_because_scripts_cannot_run_it() {
    let done = translate(
        "const a = 1;\nimport x from 'y';\nawait import('z');",
        Dialect::Hoppscotch,
    );
    assert_eq!(done.left, [(2, "import".to_owned())]);
}

#[test]
fn a_module_scripts_cannot_load_is_named_with_its_line() {
    let done = translate(
        "const _ = require('lodash');\nconst axios = require('axios');\nconst fs = require(\"fs\"), p = require('path');\nrequire('crypto-js/sha256'); require(name); // require('nanoid')",
        Dialect::Bruno,
    );
    assert_eq!(
        done.left,
        [
            (2, "require('axios')".to_owned()),
            (3, "require('fs')".to_owned()),
        ]
    );
}

#[test]
fn what_has_no_counterpart_is_named_with_its_line() {
    let done = translate(
        "const a = 1;\nconst r = await bru.runRequest('x');\nreq.url = 'y'; bru.cwd();\nres('a.b');",
        Dialect::Bruno,
    );
    assert_eq!(
        done.left,
        [
            (2, "bru.runRequest".to_owned()),
            (3, "req.url".to_owned()),
            (3, "bru.cwd".to_owned()),
            (4, "res".to_owned()),
        ]
    );
    assert!(done.code.contains("req.url = 'y'"), "{}", done.code);
}

#[test]
fn broken_source_is_returned_without_trouble() {
    for source in [
        "bru.setVar(",
        "res.headers[",
        "tc.setVar('a'",
        "(((",
        "=> => res.body.",
    ] {
        for dialect in [Dialect::Bruno, Dialect::Thunder, Dialect::Hoppscotch] {
            code(source, dialect);
        }
    }
}
