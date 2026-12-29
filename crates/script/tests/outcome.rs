//! What the caller gets back: what the script did not touch must stay as it was.

mod support;

use std::sync::Arc;

use s1post_core::{Scope, Variable};
use s1post_script::{Engine, EngineConfig, NextRequest, Outcome, Script};
use serde_json::{Map, Value, json};
use support::{FakeHost, before_request, error_of, run, run_with, scope};

fn detailed_request() -> Value {
    json!({
        "method": "PoSt",
        "url": { "raw": "{{base}}/a?x=1", "host": ["{{base}}"], "path": ["a"], "query": [{ "key": "x", "value": "1" }] },
        "header": [{ "key": "A", "value": "1", "type": "text", "warning": "w" }],
        "body": { "mode": "raw", "raw": "{{b}}", "options": { "raw": { "language": "json" } } },
        "auth": null,
        "proxy": { "host": "p" },
        "description": "mô tả",
        "lạ": [1],
    })
}

fn extra(key: &str, value: &str) -> Map<String, Value> {
    [(key.to_owned(), json!(value))].into_iter().collect()
}

fn detailed(source: &str) -> Script {
    let mut script = before_request(source);
    script.context.request = detailed_request();
    script.context.scopes.environment = Scope {
        id: Some("env-id".into()),
        name: Some("Môi trường".into()),
        values: vec![
            Variable {
                kind: Some("secret".into()),
                extra: extra("description", "biến k"),
                ..Variable::new("k", "1")
            },
            Variable {
                disabled: true,
                ..Variable::new("tắt", "2")
            },
            Variable::new("số", 1.5),
        ],
        extra: extra("color", "red"),
        ..Scope::default()
    };
    script.context.scopes.globals = scope(&[("g", json!({ "a": [1, null] }))]);
    script
}

async fn outcome_of(script: Script) -> Outcome {
    run_with(script, FakeHost::default()).await.0
}

#[tokio::test]
async fn untouched_parts_come_back_unchanged() {
    for source in [
        "",
        "pm.environment.get('k'); pm.request.url.toString(); pm.request.headers.has('a'); pm.globals.toObject();",
        "pm.request.headers.add({ key: 'B', value: '2' }); pm.request.headers.remove('B');",
        "throw new Error('hỏng');",
        "sai cú pháp",
    ] {
        let script = detailed(source);
        let before = script.context.clone();
        let outcome = outcome_of(script).await;
        assert_eq!(outcome.request, before.request, "{source}");
        assert_eq!(outcome.scopes, before.scopes, "{source}");
        assert_eq!(outcome.next_request, None);
        assert!(!outcome.skip_request && outcome.visualizer.is_none());
    }
}

#[tokio::test]
async fn editing_one_part_keeps_the_others() {
    let outcome = outcome_of(detailed(
        "pm.request.headers.upsert({ key: 'a', value: '2' });",
    ))
    .await;
    let mut expected = detailed_request();
    let headers = outcome.request["header"].clone();
    assert_eq!(
        (&headers[0]["key"], &headers[0]["value"]),
        (&json!("a"), &json!("2"))
    );
    expected["header"] = headers;
    assert_eq!(outcome.request, expected);

    let outcome = outcome_of(detailed("pm.request.url = 'http://b/{{c}}?d=e';")).await;
    let mut expected = detailed_request();
    expected["url"] = json!("http://b/{{c}}?d=e");
    assert_eq!(outcome.request, expected);
}

#[tokio::test]
async fn request_given_as_text_can_be_edited() {
    let mut script = before_request("pm.request.method = 'PUT';");
    script.context.request = json!("http://a/b");
    let outcome = outcome_of(script).await;
    assert_eq!(
        outcome.request,
        json!({ "url": "http://a/b", "method": "PUT" })
    );
}

#[tokio::test]
async fn setting_a_variable_keeps_the_details_of_the_scope() {
    let script = detailed("pm.environment.set('k', 'mới'); pm.environment.set('thêm', [1]);");
    let before = script.context.scopes.clone();
    let outcome = outcome_of(script).await;
    let mut expected = before.environment;
    expected.values[0].value = json!("mới");
    expected.values.push(Variable::new("thêm", json!([1])));
    assert_eq!(outcome.scopes.environment, expected);
    assert_eq!(outcome.scopes.globals, before.globals);
}

#[tokio::test]
async fn values_that_json_cannot_hold_are_still_saved() {
    let source = "const loop = { a: 1 }; loop.self = loop; pm.environment.set('loop', loop);
        pm.environment.set('big', 10n); pm.environment.set('nan', NaN); pm.environment.set('date', new Date(0));";
    let (outcome, _) = run(source).await;
    assert_eq!(error_of(&outcome), "");
    let values: Vec<_> = outcome
        .scopes
        .environment
        .values
        .iter()
        .map(|v| v.value.clone())
        .collect();
    assert_eq!(
        json!(values),
        json!([{ "a": 1, "self": "[Circular]" }, "10n", null, "1970-01-01T00:00:00.000Z"])
    );
}

/// The JSON reader rejects values nested more than 128 levels, and then every other variable is lost too.
#[tokio::test]
async fn deeply_nested_value_does_not_lose_the_other_variables() {
    // The cut is around 100; the reader starts rejecting around 124.
    let source = "for (const depth of [100, 101, 120, 122, 123, 124, 125, 126, 130, 5000]) {
          let deep = 1; for (let i = 0; i < depth; i += 1) deep = [deep];
          pm.environment.set('deep', deep); pm.environment.set('deep' + depth, deep);
        }
        pm.environment.set('token', 'abc');
        let fine = 1; for (let i = 0; i < 90; i += 1) fine = { fine }; pm.environment.set('fine', fine);";
    let (outcome, _) = run(source).await;
    assert_eq!(error_of(&outcome), "");
    let environment = &outcome.scopes.environment;
    assert_eq!(environment.get("token"), Some(&json!("abc")));
    assert_eq!(environment.values.len(), 13);
    let fine = environment.get("fine").unwrap().to_string();
    assert_eq!(fine.matches("fine").count(), 90);
}

#[tokio::test]
async fn unknown_keys_stay_with_their_own_duplicate_variable() {
    let mut script = before_request("pm.environment.set('a', 'mới'); pm.environment.unset('b');");
    let named = |key: &str, note: &str| Variable {
        extra: extra("description", note),
        ..Variable::new(key, "cũ")
    };
    let values = vec![
        Variable::new("a", "cũ"),
        named("b", "bị xóa"),
        named("a", "thứ hai"),
        named("a", "thứ ba"),
    ];
    script.context.scopes.environment.values = values.clone();
    let outcome = outcome_of(script).await;
    let mut expected = values;
    expected.remove(1);
    expected[2].value = json!("mới");
    assert_eq!(outcome.scopes.environment.values, expected);
}

#[tokio::test]
async fn an_odd_variable_type_does_not_lose_the_other_changes() {
    let (outcome, _) = run("pm.environment.set('a', 1); pm.environment.set('b', 2, 5);").await;
    assert_eq!(error_of(&outcome), "");
    assert_eq!(outcome.scopes.environment.get("a"), Some(&json!(1)));
    assert_eq!(outcome.scopes.environment.get("b"), Some(&json!(2)));
}

#[tokio::test]
async fn empty_variables_stay_empty_in_to_object() {
    let source = "pm.environment.set('u', undefined); pm.environment.set('n', null);
        const all = pm.environment.toObject();
        pm.globals.set('seen', String([all.u === undefined, 'u' in all, all.n === null]));";
    let (outcome, _) = run(source).await;
    assert_eq!(
        outcome.scopes.globals.get("seen"),
        Some(&json!("true,true,true"))
    );
}

#[tokio::test]
async fn next_request_and_skip() {
    let (outcome, _) = run("pm.execution.setNextRequest('Đăng xuất');").await;
    assert_eq!(
        outcome.next_request,
        Some(NextRequest::Go("Đăng xuất".into()))
    );
    let (outcome, _) = run("pm.execution.setNextRequest(null);").await;
    assert_eq!(outcome.next_request, Some(NextRequest::Stop));

    let source =
        "pm.test('a', () => {}); pm.environment.set('k', 1); pm.execution.setNextRequest('b');
        setInterval(() => {}, 1); pm.test('dở', (done) => {});
        try { pm.execution.skipRequest(); } finally { pm.environment.set('k', 2); }";
    let (outcome, _) = run_with(before_request(source), FakeHost::default()).await;
    assert!(outcome.skip_request);
    assert_eq!(error_of(&outcome), "");
    assert_eq!(outcome.scopes.environment.get("k"), Some(&json!(1)));
    assert_eq!(outcome.next_request, Some(NextRequest::Go("b".into())));
    assert_eq!(outcome.tests.len(), 1);
}

#[tokio::test]
async fn visualizer_takes_a_snapshot() {
    let (outcome, _) =
        run("const d = { a: 1 }; pm.visualizer.set('<b>{{a}}</b>', d); d.a = 2;").await;
    let visualizer = outcome.visualizer.unwrap();
    assert_eq!(visualizer.template, "<b>{{a}}</b>");
    assert_eq!(visualizer.data, json!({ "a": 1 }));
    assert_eq!(visualizer.options, Value::Null);
}

#[tokio::test]
async fn replace_in_applies_functions_like_sending_does() {
    let source = "pm.variables.set('khóa', 'abc'); pm.variables.set('lồng', '{{khóa}}');
        pm.variables.set('vòng', '{{vòng | base64}}');
        console.log(pm.variables.replaceIn('{{khóa | base64}} {{lồng|base64}} {{thiếu | base64}} {{khóa | lạ}} {{?Mã}}'));
        console.log(typeof pm.variables.replaceIn('{{vòng}}'));";
    let (outcome, host) = run(source).await;
    assert_eq!(error_of(&outcome), "");
    assert_eq!(
        host.printed(),
        "YWJj YWJj {{thiếu | base64}} {{khóa | lạ}} {{?Mã}}\nstring"
    );
}

#[tokio::test]
async fn a_wrong_response_size_names_the_two_numbers_the_right_way_round() {
    let mut script = support::script("pm.test('cỡ', () => pm.response.to.have.responseSize(3));");
    script.context.response = Some(support::response("abcde"));
    let host = run_with(script, FakeHost::default()).await.1;
    let message = match &host.tests.lock().unwrap()[0].status {
        s1post_script::TestStatus::Failed(error) => error.message.clone(),
        other => panic!("{other:?}"),
    };
    assert!(
        message.starts_with("expected response size to equal 3 but got "),
        "{message}"
    );
}

#[tokio::test]
async fn dynamic_variables_come_from_the_configuration() {
    let engine = Engine::new(EngineConfig {
        dynamic: Arc::new(|name| (name == "$guid").then(|| "id-1".into())),
        ..EngineConfig::default()
    })
    .unwrap();
    let host = Arc::new(FakeHost::default());
    let source = "console.log(pm.variables.replaceIn('{{$guid}} {{$lạ}} {{$guid}}'));
        const { Url } = require('postman-collection'); void Url;
        console.log(require('postman-collection').Property.replaceSubstitutions('{{$guid}}'));";
    engine.run(support::script(source), host.clone()).await;
    assert_eq!(host.printed(), "id-1 {{$lạ}} id-1\nid-1");
}
