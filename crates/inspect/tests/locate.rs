use s1post_inspect::json::{Segment, locate, parse};

/// `|` marks where the cursor is.
fn find(marked: &str) -> Option<(String, String)> {
    let at = marked.find('|').unwrap();
    let text = marked.replacen('|', "", 1);
    let found = locate(&text, at)?;
    let path = found.path.iter().map(|segment| match segment {
        Segment::Name(name) => format!(".{name}"),
        Segment::Index(index) => format!("[{index}]"),
    });
    Some((path.collect(), text[found.from..found.to].to_owned()))
}

fn some(path: &str, value: &str) -> Option<(String, String)> {
    Some((path.into(), value.into()))
}

#[test]
fn a_value_knows_its_path() {
    assert_eq!(
        find(r#"{"items":[1,{"giá":|12.50}]}"#),
        some(".items[1].giá", "12.50")
    );
    assert_eq!(
        find(r#"{"items":[1,{"giá":12.50|}]}"#),
        some(".items[1].giá", "12.50")
    );
    assert_eq!(find(r#"[[1,"a|b"]]"#), some("[0][1]", "\"ab\""));
    assert_eq!(find("4|2"), some("", "42"));
}

#[test]
fn a_key_stands_for_its_value() {
    assert_eq!(find(r#"{"a":1, "|b": {"c": 2}}"#), some(".b", "{\"c\": 2}"));
    assert_eq!(find(r#"{"a\n|": [1]}"#), some(".a\n", "[1]"));
    assert_eq!(find(r#"{"|a": "x"}"#), some(".a", "\"x\""));
}

#[test]
fn brackets_and_blanks_stand_for_what_is_around_them() {
    assert_eq!(find(r#"{"a": |[1, 2], "b": 3}"#), some(".a", "[1, 2]"));
    assert_eq!(find(r#"{"a": [1, 2|], "b": 3}"#), some(".a[1]", "2"));
    assert_eq!(find("{\"a\": [\n | 1\n]}"), some(".a", "[\n  1\n]"));
    assert_eq!(find("{\"a\": [1\n|]}"), some(".a", "[1\n]"));
    assert_eq!(find("{ | }"), some("", "{  }"));
}

#[test]
fn places_outside_every_value_have_no_path() {
    assert_eq!(find("| {}"), None);
    assert_eq!(find("{\"a\": |"), None);
}

#[test]
fn only_strict_json_is_parsed() {
    for text in [
        "",
        "[1,]",
        "{\"a\":1,}",
        "{a:1}",
        "[1 2]",
        "{\"a\" 1}",
        "// x\n1",
        "{{x}}",
        "[1]]",
        "nul",
        "01",
        "[,1]",
        "{\"a\":}",
        "[}",
        "{\"a\":1 \"b\":2}",
        "1 2",
        "{1:2}",
        "{\"a\"}",
        "[",
        "\"a",
    ] {
        assert!(parse(text).is_err(), "{text}");
    }
    for text in [
        "{}",
        "[]",
        " [ {\"a\":[1,-2.5e3,null,true]} ] ",
        "\"\\ud83d\"",
        "0",
    ] {
        assert_eq!(parse(text).unwrap().raw, text.trim());
    }
}
