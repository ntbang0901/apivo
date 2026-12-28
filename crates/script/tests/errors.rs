//! Errors must point at the user's own line and not expose the framework.

mod support;

use std::time::Duration;

use s1post_script::{ScriptError, TestStatus};
use support::{FakeHost, error_of, run, run_with, script};

fn frames(error: &ScriptError) -> Vec<&str> {
    let stack = error.stack.as_deref().unwrap();
    let mut lines = stack.lines();
    assert_eq!(
        lines.next().unwrap(),
        error.to_string().lines().next().unwrap()
    );
    lines.map(str::trim).collect()
}

#[tokio::test]
async fn stack_points_at_the_users_lines() {
    let (outcome, _) =
        run("const a = 1;\nfunction check() {\n  return a.b.c;\n}\n\ncheck();").await;
    let error = outcome.error.unwrap();
    assert_eq!(
        error.to_string(),
        "TypeError: Cannot read properties of undefined (reading 'c')"
    );
    let frames = frames(&error);
    assert_eq!(frames.len(), 2, "{frames:?}");
    assert!(
        frames[0].starts_with("at check (Đăng nhập:3:"),
        "{frames:?}"
    );
    assert!(frames[1].starts_with("at Đăng nhập:6:"), "{frames:?}");
}

#[tokio::test]
async fn column_is_right_on_every_line() {
    let source = "missing;\n   missing2;";
    let (outcome, _) = run(source).await;
    assert_eq!(frames(&outcome.error.unwrap()), ["at Đăng nhập:1:1"]);
    let (outcome, _) = run(&source.replace("missing;", "")).await;
    assert_eq!(frames(&outcome.error.unwrap()), ["at Đăng nhập:2:4"]);
    for source in ["const o = {}; o.go();", "\nconst o = {}; o.go();"] {
        let (outcome, _) = run(source).await;
        let line = source.lines().count();
        assert_eq!(
            frames(&outcome.error.unwrap()),
            [format!("at Đăng nhập:{line}:17")]
        );
    }
}

#[tokio::test]
async fn failed_assertion_points_at_the_test() {
    let source = "pm.test('mã', () => {\n  pm.response.to.have.status(500);\n});\n\
        pm.test('sau await', async () => {\n  await null;\n  pm.expect(1).to.equal(2);\n});";
    let (outcome, _) = run(source).await;
    let lines: Vec<String> = outcome
        .tests
        .iter()
        .map(|test| {
            let TestStatus::Failed(error) = &test.status else {
                panic!("{test:?}");
            };
            assert_eq!(error.name, "AssertionError");
            frames(error)[0].split(':').nth(1).unwrap().to_owned()
        })
        .collect();
    assert_eq!(lines, ["2", "6"]);
}

#[tokio::test]
async fn syntax_error_names_the_line_and_runs_nothing() {
    let (outcome, host) = run("console.log('a');\nconst x = ;").await;
    let error = outcome.error.unwrap();
    assert_eq!(error.name, "SyntaxError");
    assert!(
        frames(&error)[0].starts_with("at Đăng nhập:2:"),
        "{error:?}"
    );
    assert_eq!(host.printed(), "");
}

#[tokio::test]
async fn missing_bracket_is_reported_as_such() {
    let (outcome, _) = run("if (true) {\n  pm.test('a');").await;
    assert_eq!(error_of(&outcome), "SyntaxError: Unexpected end of input");
}

#[tokio::test]
async fn extra_closing_brace_is_reported_as_such() {
    for source in ["if (true) {\n}}", "pm.test('a', () => {});\n}"] {
        let (outcome, _) = run(source).await;
        assert_eq!(
            error_of(&outcome),
            "SyntaxError: Unexpected token '}'",
            "{source}"
        );
    }
}

/// A user printing `error.stack` must also see the right script name and line.
#[tokio::test]
async fn stack_read_by_the_script_points_at_the_same_lines() {
    let source = "const a = (() => new Error('x'))();\nconst b = new Error('y');\nconsole.log(a.stack, b.stack);";
    let (_, host) = run(source).await;
    let printed = host.printed();
    for line in ["(Đăng nhập:1:", "(Đăng nhập:2:"] {
        assert!(printed.contains(line), "{printed}");
    }
    assert!(!printed.contains(":3:"), "{printed}");
}

#[tokio::test]
async fn strange_script_names_do_not_break_the_stack() {
    for (name, shown) in [("", "script"), ("a (b):1:2\nhai", "a (b):1:2 hai")] {
        let mut script = script("const a = 1;\nmissing;");
        script.name = name.into();
        let (outcome, _) = run_with(script, FakeHost::default()).await;
        let error = outcome.error.unwrap();
        assert_eq!(frames(&error), [format!("at {shown}:2:1")]);
    }
}

/// Engine messages are rewritten to look familiar, but messages the user wrote stay word for word.
#[tokio::test]
async fn messages_written_by_the_user_are_kept() {
    let own_class = "class LoginError extends Error { constructor(text) { super(text); this.name = 'TypeError'; } }\n";
    for (source, message) in [
        ("throw new Error('?');", "token is not initialized"),
        ("throw new ReferenceError('?');", "token is not initialized"),
        ("throw new TypeError('?');", "not a function"),
        ("throw TypeError('?');", "cannot read property"),
        (
            "class LoginError extends TypeError { constructor(text) { super(text); } }\nthrow new LoginError('?');",
            "not a function",
        ),
        (
            &format!("{own_class}throw new LoginError('?');"),
            "not a function",
        ),
        (
            "const e = new Error('?'); e.name = 'InternalError'; throw e;",
            "out of memory",
        ),
    ] {
        let source = source.replace('?', message);
        let (outcome, _) = run(&source).await;
        assert_eq!(outcome.error.unwrap().message, message, "{source}");
    }
}

/// Old scripts often have this line and still assign undeclared variables. It has no effect there.
#[tokio::test]
async fn use_strict_at_the_top_is_only_a_string() {
    let source = "'use strict';\ntotal = 1;\npm.environment.set('total', total);";
    let (outcome, _) = run(source).await;
    assert_eq!(error_of(&outcome), "");
    assert_eq!(outcome.scopes.environment.values.len(), 1);
}

#[tokio::test]
async fn script_ending_in_a_comment_still_runs() {
    let (outcome, host) = run("console.log(1); // hết").await;
    assert_eq!(
        (error_of(&outcome), host.printed()),
        (String::new(), "1".into())
    );
}

#[tokio::test]
async fn wrong_calls_name_the_function_only_when_sure() {
    let cases = [
        ("pm.response.jsn();", "pm.response.jsn is not a function"),
        ("const f = undefined; f(1);", "f is not a function"),
        (
            "pm.response.json().x();",
            "pm.response.json(...).x is not a function",
        ),
        ("const T = 1; new T();", "T is not a constructor"),
        ("[1].map(5);", "the called value is not a function"),
        (
            "const g = () => 1; g()();",
            "the called value is not a function",
        ),
    ];
    for (source, expected) in cases {
        let (outcome, _) = run(source).await;
        assert_eq!(
            error_of(&outcome),
            format!("TypeError: {expected}"),
            "{source}"
        );
    }
}

/// A script squeezed onto one very long line is common when users paste a whole minified library.
#[tokio::test]
async fn errors_on_a_very_long_line_are_reported_quickly() {
    let padding = "a".repeat(200_000);
    let source = format!("const text = '{padding}'; const o = {{}}; o.go();");
    let (outcome, _) = run(&source).await;
    assert_eq!(
        outcome.error.as_ref().unwrap().to_string(),
        "TypeError: o.go is not a function"
    );
    assert!(
        outcome.elapsed < Duration::from_secs(2),
        "{:?}",
        outcome.elapsed
    );
}

#[tokio::test]
async fn uncaught_errors_outside_the_main_body_are_reported() {
    for source in [
        "setTimeout(() => { throw new Error('q'); }, 1);",
        "Promise.reject(new Error('q'));",
        "(async () => { await null; throw new Error('q'); })();",
        "pm.sendRequest('http://127.0.0.1:1/', () => { throw new Error('q'); });",
        "const p = Promise.reject(new Error('q')); setTimeout(() => p.catch(() => {}), 5);",
    ] {
        let (outcome, _) = run(&format!("{source}\npm.test('a', () => {{}});")).await;
        assert_eq!(error_of(&outcome), "Error: q", "{source}");
        assert_eq!(outcome.tests.len(), 1);
    }
    let (outcome, _) = run("const p = Promise.reject(new Error('q')); p.catch(() => {});").await;
    assert_eq!(error_of(&outcome), "");
}

#[tokio::test]
async fn only_the_first_error_is_kept_and_the_rest_are_printed() {
    let (outcome, host) =
        run("setTimeout(() => { throw new Error('hai'); }, 1); throw new Error('một');").await;
    assert_eq!(error_of(&outcome), "Error: một");
    assert!(
        host.printed().starts_with("Error: hai"),
        "{}",
        host.printed()
    );
}

#[tokio::test]
async fn timeout_says_where_the_script_was() {
    let mut script = script("function spin() {\n  for (;;);\n}\n\nspin();");
    script.timeout = Some(Duration::from_millis(100));
    let (outcome, _) = run_with(script, FakeHost::default()).await;
    let error = outcome.error.unwrap();
    assert!(
        frames(&error)[0].starts_with("at spin (Đăng nhập:"),
        "{error:?}"
    );
    assert_eq!(frames(&error)[1], "at Đăng nhập:5:1");
}

#[tokio::test]
async fn unreadable_errors_do_not_lose_the_results() {
    for source in [
        "const e = new Error('x'); Object.defineProperty(e, 'stack', { get() { throw e; } }); throw e;",
        "const e = {}; Object.defineProperty(e, 'message', { get() { throw 1; } }); throw e;",
        "const { proxy, revoke } = Proxy.revocable({}, {}); revoke(); throw proxy;",
        "throw { toJSON() { throw 1; }, get name() { throw 1; } };",
    ] {
        let source = format!("pm.test('a', () => {{}}); pm.environment.set('k', 1); {source}");
        let (outcome, _) = run(&source).await;
        assert_eq!(
            error_of(&outcome),
            "Error: the script threw a value that cannot be read",
            "{source}"
        );
        assert_eq!(outcome.tests.len(), 1);
        assert_eq!(outcome.scopes.environment.values.len(), 1);
    }
}

#[tokio::test]
async fn columns_never_go_below_one() {
    // The empty loop is on the first line: QuickJS does not know the position and only gives 1:1 of the whole file.
    let mut script = script("pm.test('a', () => { for (;;); });");
    script.timeout = Some(Duration::from_millis(100));
    let (outcome, _) = run_with(script, FakeHost::default()).await;
    for frame in frames(&outcome.error.unwrap()) {
        let column = frame.trim_end_matches(')').rsplit(':').next().unwrap();
        let column: i32 = column.parse().unwrap();
        assert!(column >= 1, "{frame}");
    }
}
