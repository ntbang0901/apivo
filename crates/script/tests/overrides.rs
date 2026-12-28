//! Scripts overwriting JavaScript built-ins, by accident or on purpose. The framework must still print, record tests and save variables.

mod support;

use s1post_script::TestStatus;
use serde_json::json;
use support::{error_of, run};

#[tokio::test]
async fn replaced_globals_do_not_lose_the_results() {
    for change in [
        "JSON = null;",
        "JSON = JSON.parse(pm.response.text());",
        "JSON.stringify = () => 'hỏng'; JSON.parse = null;",
        "Date = new Date();",
        "Object = null; Array = null; Map = null; Set = null; Promise = null;",
        "String = null; Number = null; Error = null; TypeError = null; RegExp = null; Math = null;",
        "for (const key of ['JSON', 'Object', 'Map', 'Error', 'pm', 'console']) delete globalThis[key];",
        "Object.freeze(Object.prototype); Object.freeze(Error.prototype); Object.freeze(Array.prototype);",
        "Object.prototype.extra = 1; Array.prototype.more = () => 1;",
    ] {
        let source = format!(
            "const {{ test, expect, environment }} = pm; const {{ log }} = console;
             environment.set('before', {{ a: 1 }});
             {change}
             log('in', [1]);
             environment.set('after', 2);
             test('đạt', () => {{}});
             test('hỏng', () => {{ throw 'sai'; }});"
        );
        let (outcome, host) = run(&source).await;
        assert_eq!(error_of(&outcome), "", "{change}");
        assert_eq!(host.lines(), [json!(["log", "in", [1]])], "{change}");
        let environment = &outcome.scopes.environment;
        assert_eq!(
            environment.get("before"),
            Some(&json!({ "a": 1 })),
            "{change}"
        );
        assert_eq!(environment.get("after"), Some(&json!(2)), "{change}");
        assert_eq!(outcome.tests[0].status, TestStatus::Passed, "{change}");
        let TestStatus::Failed(error) = &outcome.tests[1].status else {
            panic!("{change}: {:?}", outcome.tests);
        };
        assert_eq!(error.to_string(), "Error: sai", "{change}");
    }
}

/// These functions being broken cannot be worked around. At least the user has to know why.
#[tokio::test]
async fn broken_builtin_methods_are_named_as_the_cause() {
    let source = "pm.environment.set('a', 1); Object.prototype.toJSON = () => 'y';";
    let error = error_of(&run(source).await.0);
    assert!(error.contains("overwrote a built-in"), "{error}");
}
