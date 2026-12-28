use s1post_inspect::{Problem, json::pretty};

fn nice(text: &str) -> String {
    pretty(text, "  ").unwrap()
}

fn problem(text: &str) -> (usize, usize, String) {
    let Problem {
        message,
        line,
        column,
    } = pretty(text, "  ").unwrap_err();
    (line, column, message)
}

#[test]
fn nested_values_get_one_line_each() {
    assert_eq!(
        nice(r#"{"b":[1,{"x":null}],"a":"y"}"#),
        "{\n  \"b\": [\n    1,\n    {\n      \"x\": null\n    }\n  ],\n  \"a\": \"y\"\n}"
    );
}

#[test]
fn numbers_and_escapes_are_kept_as_written() {
    let text = r#"[12345678901234567890.1230, 1E+2, -0.0, "\u00e9\/ : , {", "é"]"#;
    assert_eq!(
        nice(text),
        "[\n  12345678901234567890.1230,\n  1E+2,\n  -0.0,\n  \"\\u00e9\\/ : , {\",\n  \"é\"\n]"
    );
}

#[test]
fn empty_containers_stay_on_one_line() {
    assert_eq!(
        nice("{ \"a\" : [ ] , \"b\":{\n} }"),
        "{\n  \"a\": [],\n  \"b\": {}\n}"
    );
    assert_eq!(nice("[]"), "[]");
}

#[test]
fn a_single_value_is_fine() {
    assert_eq!(nice(" 42 "), "42");
    assert_eq!(nice("\"a b\""), "\"a b\"");
    assert_eq!(nice("  \n "), "");
}

#[test]
fn templates_are_values_even_without_quotes() {
    assert_eq!(
        nice(r#"{"id":{{id}},"n":{{a}}{{b}},"s":"{{ x }}",{{key}}:1,"o":{"p":{{q}}}}"#),
        "{\n  \"id\": {{id}},\n  \"n\": {{a}}{{b}},\n  \"s\": \"{{ x }}\",\n  {{key}}: 1,\n  \"o\": {\n    \"p\": {{q}}\n  }\n}"
    );
}

#[test]
fn comments_survive() {
    let text =
        "// đầu\n{ // mở\n\"a\": 1, // một\n// riêng\n\"b\": /* giữa */ 2 // hai\n}\n// cuối";
    assert_eq!(
        nice(text),
        "// đầu\n{ // mở\n  \"a\": 1, // một\n  // riêng\n  \"b\": /* giữa */ 2 // hai\n}\n// cuối"
    );
    assert_eq!(nice("[ // trống\n]"), "[ // trống\n]");
    assert_eq!(nice("[1 // một\n,2]"), "[\n  1 // một\n  ,\n  2\n]");
}

#[test]
fn lines_of_json_stay_separate() {
    assert_eq!(
        nice("{\"a\":1}\n{\"a\":2}"),
        "{\n  \"a\": 1\n}\n{\n  \"a\": 2\n}"
    );
}

#[test]
fn a_trailing_comma_is_left_alone() {
    assert_eq!(nice("[1,2,]"), "[\n  1,\n  2,\n]");
}

#[test]
fn the_indent_is_chosen_by_the_caller() {
    assert_eq!(pretty("[1]", "\t").unwrap(), "[\n\t1\n]");
}

#[test]
fn formatting_twice_changes_nothing() {
    for text in [
        r#"{"a":[1,2,{"b":[]}],"c":"d"}"#,
        "// x\n{ // y\n\"a\": 1 /* z */, \"b\": [ /* t */ ] }",
        "{{a}} [1, {{b}}]",
    ] {
        let once = nice(text);
        assert_eq!(nice(&once), once);
    }
}

#[test]
fn problems_point_at_the_place() {
    assert_eq!(
        problem("{\n  \"é\": 1\n  \"b\": 2\n}"),
        (3, 3, "missing comma".into())
    );
    assert_eq!(problem("{\"é\" 1}"), (1, 6, "missing colon".into()));
    assert_eq!(problem("[1, 2"), (1, 1, "this [ is never closed".into()));
    assert_eq!(
        problem("[1}"),
        (1, 3, "] is expected to close the [ on line 1".into())
    );
    assert_eq!(problem("1]"), (1, 2, "unexpected ]".into()));
    assert_eq!(
        problem("[\"abc\n]"),
        (1, 2, "this string is never closed".into())
    );
    assert_eq!(problem("[1,,2]"), (1, 4, "missing value".into()));
    assert_eq!(problem("{\"a\":}"), (1, 6, "missing value".into()));
}

#[test]
fn deep_nesting_costs_neither_the_stack_nor_the_memory() {
    let depth = 20_000;
    let text = "[".repeat(depth) + &"]".repeat(depth);
    assert!(nice(&text).len() < text.len() * 300);
}
