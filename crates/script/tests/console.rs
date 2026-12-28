//! Printing to the console must not break a script, and built-in libraries print nothing on their own.

mod support;

use serde_json::json;
use support::{FakeHost, error_of, run, run_with, script};

/// A dozen objects pointing at each other are enough for following every branch to take billions of steps.
#[tokio::test]
async fn shared_objects_are_not_printed_over_and_over() {
    let source = "let item = { end: 1 };
        for (let i = 0; i < 40; i += 1) item = { left: item, right: item };
        console.log(item); console.log('sau');";
    let (outcome, host) = run(source).await;
    assert_eq!(error_of(&outcome), "");
    assert_eq!(host.lines()[1], json!(["log", "sau"]));
}

#[tokio::test]
async fn cheerio_selection_can_be_printed() {
    let mut script = script(
        "const $ = require('cheerio').load(pm.response.text()); console.log($('li')); console.log($('li').length);",
    );
    let page = format!("<ul>{}</ul>", "<li class=\"a\"><b>x</b></li>".repeat(200));
    script.context.response = Some(support::response(&page));
    let (outcome, host) = run_with(script, FakeHost::default()).await;
    assert_eq!(error_of(&outcome), "");
    assert_eq!(host.lines()[1], json!(["log", 200]));
}

#[tokio::test]
async fn huge_values_are_cut_instead_of_filling_memory() {
    let source = "const rows = Array.from({ length: 400000 }, (_, id) => ({ id, name: 'tên ' + id, tags: ['a', 'b'] }));
        console.log(rows); console.log(rows.length);";
    let (outcome, host) = run(source).await;
    assert_eq!(error_of(&outcome), "");
    let lines = host.lines();
    let shown = lines[0][1].as_array().unwrap();
    assert_eq!(
        shown[1],
        json!({ "id": 1, "name": "tên 1", "tags": ["a", "b"] })
    );
    assert!(shown.len() < 100_000, "{}", shown.len());
    let last = shown.last().unwrap().as_str().unwrap();
    assert!(last.contains("not printed in full"), "{last}");
    assert_eq!(lines[1], json!(["log", 400_000]));
}

#[tokio::test]
async fn values_that_refuse_to_be_read_do_not_break_the_script() {
    let source = "const { proxy, revoke } = Proxy.revocable({}, {}); revoke();
        console.log(proxy);
        console.log({ get bad() { throw new Error('không đọc được'); } });
        console.log({ get [Symbol.toStringTag]() { throw null; } });
        console.log('sau');";
    let (outcome, host) = run(source).await;
    assert_eq!(error_of(&outcome), "");
    assert_eq!(host.lines().len(), 4);
    assert_eq!(host.lines()[3], json!(["log", "sau"]));
}

#[tokio::test]
async fn bundled_libraries_stay_silent() {
    let source = "const moment = require('moment'); const Ajv = require('ajv');
        moment('25/12/2024'); moment().add('day', 1);
        new Ajv({ unknownFormats: 'ignore' }).compile({ type: 'string', format: 'lạ' });";
    let (outcome, host) = run(source).await;
    assert_eq!(error_of(&outcome), "");
    assert_eq!(host.printed(), "");
}

#[tokio::test]
async fn a_logger_given_by_the_user_is_still_used() {
    let source = "const Ajv = require('ajv');
        new Ajv({ unknownFormats: 'ignore', logger: console }).compile({ type: 'string', format: 'lạ' });";
    let (outcome, host) = run(source).await;
    assert_eq!(error_of(&outcome), "");
    assert!(host.printed().contains("lạ"), "{}", host.printed());
}
