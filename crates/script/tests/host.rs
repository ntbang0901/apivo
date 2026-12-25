//! Những việc script nhờ bên ngoài làm.

mod support;

use std::{collections::HashMap, sync::Mutex};

use s1post_script::{TestStatus, VaultCall};
use serde_json::json;
use support::{BASE, FakeHost, before_request, error_of, response, run, run_with, scope, script};

#[tokio::test]
async fn vault() {
    let host = FakeHost {
        vault: Mutex::new(HashMap::from([("key".into(), "bí mật".into())])),
        ..FakeHost::default()
    };
    let source = "console.log(await pm.vault.get('key'), await pm.vault.get('none'));
        console.log(await pm.vault.set('n', 5), await pm.vault.get('n'));
        await pm.vault.unset('key');
        try { await pm.vault.get('denied'); } catch (e) { console.log(e.name, e.message); }";
    let (outcome, host) = run_with(script(source), host).await;
    assert_eq!(error_of(&outcome), "");
    assert_eq!(
        host.printed(),
        "bí mật undefined\nundefined 5\nError Vault access denied"
    );
    assert_eq!(
        *host.vault.lock().unwrap(),
        HashMap::from([("n".into(), "5".into())])
    );
}

#[test]
fn secret_values_are_not_shown_by_debug() {
    let call = VaultCall::Set {
        key: "khóa".into(),
        value: "mật khẩu".into(),
    };
    let shown = format!("{call:?}");
    assert!(shown.contains("khóa"), "{shown}");
    assert!(!shown.contains("mật khẩu"), "{shown}");
}

#[tokio::test]
async fn run_request() {
    let host = FakeHost::replying("Đăng nhập", 201, r#"{"token":"t"}"#);
    let source =
        "const r = await pm.execution.runRequest('Đăng nhập', { variables: { user: 'a', n: 1 } });
        console.log(r.code, r.json().token);
        pm.expect(r).to.have.status(201);
        console.log(await pm.execution.runRequest('bị bỏ qua'));
        pm.execution.runRequest('Đăng nhập', (e, again) => console.log(e, again.code));
        try { await pm.execution.runRequest(); } catch (e) { console.log(e.name); }";
    let (outcome, host) = run_with(script(source), host).await;
    assert_eq!(error_of(&outcome), "");
    assert_eq!(host.printed(), "201 t\nnull\nTypeError\nnull 201");
    let ran = host.ran.lock().unwrap();
    assert_eq!(json!(ran[0].variables), json!({ "user": "a", "n": 1 }));
    assert_eq!(ran.len(), 3);
}

#[tokio::test]
async fn nested_request_shares_its_variables_with_the_script() {
    let host = FakeHost {
        on_run: Some(|scopes| {
            scopes.environment.set("token", "mới");
            scopes.environment.values.retain(|known| known.key != "cũ");
            scopes.local.set("riêng", "x");
        }),
        ..FakeHost::replying("Đăng nhập", 200, "{}")
    };
    let mut script = script(
        "pm.environment.set('trước', 1); pm.variables.set('cục bộ', 2);
         const running = pm.execution.runRequest('Đăng nhập');
         pm.environment.set('trong lúc chờ', 3);
         console.log(pm.environment.has('token'));
         await running;
         console.log(pm.environment.get('token'), pm.environment.has('cũ'), pm.variables.has('riêng'));",
    );
    script.context.scopes.environment = scope(&[("cũ", json!("a")), ("giữ", json!("b"))]);
    let (outcome, host) = run_with(script, host).await;
    assert_eq!(error_of(&outcome), "");
    assert_eq!(host.printed(), "false\nmới false false");

    let ran = host.ran.lock().unwrap();
    let seen = &ran[0].scopes;
    assert_eq!(seen.environment.get("trước"), Some(&json!(1)));
    assert_eq!(seen.environment.get("giữ"), Some(&json!("b")));
    assert_eq!(seen.local.get("cục bộ"), Some(&json!(2)));

    let environment = &outcome.scopes.environment;
    let names: Vec<_> = environment.values.iter().map(|v| v.key.as_str()).collect();
    assert_eq!(names, ["giữ", "trước", "trong lúc chờ", "token"]);
    assert!(outcome.scopes.local.get("riêng").is_none());
}

#[tokio::test]
async fn variables_changed_before_a_nested_failure_are_kept() {
    let host = FakeHost {
        on_run: Some(|scopes| scopes.globals.set("đã chạy", true)),
        ..FakeHost::default()
    };
    let source = "try { await pm.execution.runRequest('hỏng'); } catch (e) { console.log(e.message, e.code); }";
    let (outcome, host) = run_with(script(source), host).await;
    assert_eq!(host.printed(), "không kết nối được ECONNREFUSED");
    assert_eq!(outcome.scopes.globals.get("đã chạy"), Some(&json!(true)));
}

#[tokio::test]
async fn location_names_the_whole_path_and_the_owner() {
    let mut script =
        script("console.log(pm.execution.location.join(' > '), pm.execution.location.current);");
    script.context.location = vec!["C".into(), "F".into(), "R".into()];
    script.context.owner = "F".into();
    let (_, host) = run_with(script, FakeHost::default()).await;
    assert_eq!(host.printed(), "C > F > R F");
}

#[tokio::test]
async fn request_to_send_keeps_its_original_text() {
    let source = format!(
        "await pm.sendRequest({{ url: {{ raw: '{BASE}/:id/b?q={{{{v}}}}&z#h' }}, method: 'POST',
           body: {{ mode: 'raw', raw: {{ a: 1 }}, options: {{ raw: {{ language: 'json' }} }} }} }});"
    );
    let (_, host) = run(&source).await;
    let sent = host.sent.lock().unwrap();
    assert_eq!(
        sent[0]["url"]["raw"],
        format!("{BASE}/:id/b?q={{{{v}}}}&z#h")
    );
    assert_eq!(sent[0]["url"]["path"], json!([":id", "b"]));
    assert_eq!(sent[0]["method"], "POST");
    assert_eq!(
        sent[0]["body"],
        json!({ "mode": "raw", "raw": r#"{"a":1}"#, "options": { "raw": { "language": "json" } } })
    );
}

#[tokio::test]
async fn cookie_written_by_a_script_reaches_the_host_whole() {
    let source = "const jar = pm.cookies.jar();
        await jar.set('http://a.vn/x', { name: 'n', value: 'v w', domain: 'a.vn', path: '/x', secure: true,
          httpOnly: true, expires: new Date(5000), sameSite: 'Lax' });
        await jar.set('http://a.vn/x', 'text=1; Max-Age=60; Path=/p');";
    let before = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let (outcome, host) = run(source).await;
    assert_eq!(error_of(&outcome), "");
    let jar = host.jar.lock().unwrap();
    assert_eq!(
        serde_json::to_value(&jar[0]).unwrap(),
        json!({ "name": "n", "value": "v w", "domain": "a.vn", "hostOnly": false, "path": "/x",
            "expires": 5, "secure": true, "httpOnly": true, "sameSite": "Lax" })
    );
    assert_eq!(
        (&*jar[1].name, &*jar[1].path, jar[1].host_only),
        ("text", "/p", true)
    );
    let expires = jar[1].expires.unwrap() - before;
    assert!((60..70).contains(&expires), "{expires}");
}

#[tokio::test]
async fn results_and_console_arrive_as_they_happen() {
    let source =
        "pm.test('sớm', () => {}); console.log('giữa'); console.clear(); console.log('cuối');
        pm.test('muộn', async () => { await null; }); pm.test.skip('bỏ');";
    let (outcome, host) = run(source).await;
    assert_eq!(host.printed(), "cuối");
    let live: Vec<_> = host
        .tests
        .lock()
        .unwrap()
        .iter()
        .map(|test| test.name.clone())
        .collect();
    assert_eq!(live, ["sớm", "bỏ", "muộn"]);
    let ordered: Vec<_> = outcome
        .tests
        .iter()
        .map(|test| (&*test.name, test.index))
        .collect();
    assert_eq!(ordered, [("sớm", 0), ("muộn", 1), ("bỏ", 2)]);
    assert_eq!(outcome.tests[2].status, TestStatus::Skipped);
}

#[tokio::test]
async fn half_a_character_does_not_lose_the_rest() {
    let source = r"console.log('a\ud83d', { k: '\\ud83d' }, '😀'); pm.test('t\udc00', () => {});
        pm.environment.set('v', 'x\ud800y');";
    let (outcome, host) = run(source).await;
    assert_eq!(error_of(&outcome), "");
    assert_eq!(
        host.lines(),
        [json!(["log", "a\u{fffd}", { "k": "\\ud83d" }, "😀"])]
    );
    assert_eq!(outcome.tests[0].name, "t\u{fffd}");
    assert_eq!(
        outcome.scopes.environment.get("v"),
        Some(&json!("x\u{fffd}y"))
    );
}

#[tokio::test]
async fn large_binary_body_is_read_correctly() {
    let bytes: Vec<u8> = (0..2_000_000u32).map(|n| (n % 251) as u8).collect();
    let mut script = script(
        "console.log(pm.response.stream.length ?? pm.response.stream.byteLength, pm.response.stream[1000]);
         console.log(pm.response.size().body, pm.response.dataURI().length);",
    );
    let mut view = response("");
    view.size = 1_000_000;
    view.body = bytes.into();
    script.context.response = Some(view);
    let (outcome, host) = run_with(script, FakeHost::default()).await;
    assert_eq!(error_of(&outcome), "");
    let prefix = "data:application/json;base64, ".len();
    assert_eq!(
        host.printed(),
        format!(
            "2000000 {}\n2000000 {}",
            1000 % 251,
            prefix + 2_000_000usize.div_ceil(3) * 4
        )
    );
}

#[tokio::test]
async fn a_test_script_sees_an_empty_response_when_the_request_failed() {
    let mut script = script(
        "const show = (read) => { try { return String(read()); } catch (e) { return e.name; } };
         const { response } = pm;
         console.log(typeof response, show(() => response.code), show(() => response.text()), show(() => response.json()));
         console.log(show(() => response.responseTime), JSON.stringify(response.size()), response.headers.all().length);
         console.log(show(() => response.to.have.status(200)), show(() => response.to.be.ok), show(() => response.reason()));
         console.log(JSON.stringify(responseCode), show(() => responseBody), show(() => responseTime));",
    );
    script.context.response = None;
    let (outcome, host) = run_with(script, FakeHost::default()).await;
    assert_eq!(error_of(&outcome), "");
    let printed = host.printed();
    let lines: Vec<_> = printed
        .lines()
        .filter(|line| !line.contains("deprecated"))
        .collect();
    assert_eq!(
        lines,
        [
            "object undefined undefined JSONError",
            r#"undefined {"body":0,"header":32,"total":32} 0"#,
            "AssertionError AssertionError undefined",
            "{} undefined undefined",
        ]
    );
}

#[tokio::test]
async fn request_script_has_no_response() {
    let (outcome, host) = run_with(
        before_request("console.log(typeof pm.response, typeof pm.request, pm.info.eventName);"),
        FakeHost::default(),
    )
    .await;
    assert_eq!(error_of(&outcome), "");
    assert_eq!(host.printed(), "undefined object prerequest");
}
