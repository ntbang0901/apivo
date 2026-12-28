use std::time::{Duration, Instant};

use s1post_inspect::diff::{
    Answer, Body, Change, ChangeKind, Diff, Form, Rules, answers, check, texts,
};

const LIMIT: Duration = Duration::from_secs(20);

fn diff_with(left: &str, right: &str, rules: &Rules) -> Diff {
    texts(left, right, rules, LIMIT)
}

fn diff(left: &str, right: &str) -> Diff {
    diff_with(left, right, &Rules::default())
}

fn ignoring(paths: &[&str]) -> Rules {
    Rules {
        ignored: paths.iter().map(ToString::to_string).collect(),
        ..Rules::default()
    }
}

/// Each difference written as one line, to compare them all at once.
fn short(change: &Change) -> String {
    let kind = match change.kind {
        ChangeKind::Added => "+",
        ChangeKind::Removed => "-",
        ChangeKind::Changed => "~",
        ChangeKind::Order => "#",
    };
    let value = |value: &Option<String>| value.clone().unwrap_or_default();
    match change.kind {
        ChangeKind::Added => format!("{kind} {} {}", change.path, value(&change.right)),
        ChangeKind::Removed => format!("{kind} {} {}", change.path, value(&change.left)),
        ChangeKind::Order => format!("{kind} {}", change.path),
        ChangeKind::Changed => format!(
            "{kind} {} {} > {}",
            change.path,
            value(&change.left),
            value(&change.right)
        ),
    }
}

fn found(diff: &Diff) -> Vec<String> {
    assert_eq!(diff.count, diff.changes.len());
    diff.changes.iter().map(short).collect()
}

#[test]
fn says_which_paths_were_added_removed_and_changed() {
    let left = r#"{"name":"An","age":20,"address":{"city":"Huế","old":true}}"#;
    let right = r#"{"name":"An","age":21,"address":{"city":"Huế"},"tags":["a"]}"#;
    let diff = diff(left, right);
    assert_eq!(diff.form, Form::Json);
    assert_eq!(
        found(&diff),
        [
            "~ $.age 20 > 21",
            "- $.address.old true",
            r#"+ $.tags ["a"]"#
        ]
    );
}

#[test]
fn same_data_written_differently_is_the_same() {
    let left = r#"{"b":[1.0,2e2],"a":"é"}"#;
    let right = "{\n  \"a\": \"\\u00e9\",\n  \"b\": [1, 200]\n}";
    assert_eq!(found(&diff(left, right)), Vec::<String>::new());
}

#[test]
fn numbers_past_the_safe_range_are_compared_exactly() {
    let diff = diff(r#"{"id":9007199254740993}"#, r#"{"id":9007199254740992}"#);
    assert_eq!(found(&diff), ["~ $.id 9007199254740993 > 9007199254740992"]);
}

#[test]
fn type_changes_are_changes() {
    assert_eq!(
        found(&diff(r#"{"a":1,"b":null}"#, r#"{"a":"1","b":[]}"#)),
        [r#"~ $.a 1 > "1""#, "~ $.b null > []"]
    );
    assert_eq!(found(&diff("1", "[1]")), ["~ $ 1 > [1]"]);
}

#[test]
fn names_that_are_not_plain_words_are_quoted_in_the_path() {
    let diff = diff(
        r#"{"a b":{"it's":1},"tên":1,"":1}"#,
        r#"{"a b":{"it's":2},"tên":2,"":2}"#,
    );
    assert_eq!(
        found(&diff),
        [
            r"~ $['a b']['it\'s'] 1 > 2",
            "~ $.tên 1 > 2",
            "~ $[''] 1 > 2"
        ]
    );
    let rules = ignoring(&[r"$['a b']['it\'s']", "$.tên", "$['']"]);
    let again = diff_with(r#"{"a b":{"it's":1}}"#, r#"{"a b":{"it's":2}}"#, &rules);
    assert_eq!(again.count, 0);
    assert!(again.unread.is_empty());
}

#[test]
fn an_item_inserted_in_a_list_is_one_change() {
    let left = r#"[{"id":1,"n":"a"},{"id":2,"n":"b"},{"id":3,"n":"c"}]"#;
    let right = r#"[{"id":1,"n":"a"},{"id":9,"n":"x"},{"id":2,"n":"B"},{"id":3,"n":"c"}]"#;
    assert_eq!(
        found(&diff(left, right)),
        [r#"+ $[1] {"id":9,"n":"x"}"#, r#"~ $[1].n "b" > "B""#]
    );
}

#[test]
fn items_of_equal_count_are_paired_in_place() {
    let left = r#"{"items":[{"id":"x1","at":1},{"id":"x2","at":2}]}"#;
    let right = r#"{"items":[{"id":"y1","at":3},{"id":"y2","at":4}]}"#;
    let diff = diff(left, right);
    assert_eq!(diff.count, 4);
    assert_eq!(diff.changes[0].path, "$.items[0].id");
    assert_eq!(diff.changes[0].pattern, "$.items[*].id");
    let rules = ignoring(&["$.items[*].id", "$..at"]);
    assert_eq!(diff_with(left, right, &rules).count, 0);
}

#[test]
fn scalars_in_a_list() {
    assert_eq!(found(&diff("[1,2,3]", "[1,5,3]")), ["~ $[1] 2 > 5"]);
    assert_eq!(found(&diff("[1,2,3]", "[2,3]")), ["- $[0] 1"]);
    assert_eq!(found(&diff("[]", "[1]")), ["+ $[0] 1"]);
}

#[test]
fn list_order_matters_until_told_otherwise() {
    let (left, right) = (r#"["a","b","c"]"#, r#"["c","a","b"]"#);
    assert_eq!(diff(left, right).count, 2);
    let rules = Rules {
        any_order: true,
        ..Rules::default()
    };
    assert_eq!(diff_with(left, right, &rules).count, 0);
    assert_eq!(diff_with("[1,1,2]", "[2,1]", &rules).count, 1);
}

#[test]
fn any_order_pairs_the_most_alike() {
    let rules = Rules {
        any_order: true,
        ..Rules::default()
    };
    let left = r#"[{"id":1,"n":"a","k":1},{"id":2,"n":"b","k":1}]"#;
    let right = r#"[{"id":2,"n":"B","k":1},{"id":1,"n":"a","k":1}]"#;
    assert_eq!(
        found(&diff_with(left, right, &rules)),
        [r#"~ $[1].n "b" > "B""#]
    );
}

#[test]
fn lists_can_be_paired_by_a_key() {
    let rules = Rules {
        key: "sku".into(),
        ..Rules::default()
    };
    let left = r#"[{"sku":"a","q":1},{"sku":"b","q":1}]"#;
    let right = r#"[{"sku":"b","q":2},{"sku":"a","q":1},{"sku":"c","q":1}]"#;
    let diff = diff_with(left, right, &rules);
    assert_eq!(
        found(&diff),
        ["# $", "~ $[1].q 1 > 2", r#"+ $[2] {"sku":"c","q":1}"#]
    );
    let rules = Rules {
        any_order: true,
        ..rules
    };
    assert_eq!(diff_with(left, right, &rules).count, 2);
}

#[test]
fn key_order_matters_only_when_asked() {
    let (left, right) = (
        r#"{"a":1,"b":{"c":1,"d":2}}"#,
        r#"{"b":{"d":2,"c":1},"a":1}"#,
    );
    assert_eq!(diff(left, right).count, 0);
    let rules = Rules {
        key_order: true,
        ..Rules::default()
    };
    assert_eq!(found(&diff_with(left, right, &rules)), ["# $", "# $.b"]);
}

#[test]
fn repeated_keys_are_all_compared() {
    assert_eq!(
        found(&diff(r#"{"a":1,"a":2}"#, r#"{"a":1,"a":3}"#)),
        ["~ $.a 2 > 3"]
    );
}

#[test]
fn the_right_side_is_laid_out_like_the_left() {
    let diff = diff(r#"{"a":1,"b":2,"c":3}"#, r#"{"new":0,"c":3,"b":5,"a":1}"#);
    assert_eq!(diff.left, "{\n  \"a\": 1,\n  \"b\": 2,\n  \"c\": 3\n}");
    assert_eq!(
        diff.right,
        "{\n  \"a\": 1,\n  \"b\": 5,\n  \"c\": 3,\n  \"new\": 0\n}"
    );
    assert!(diff.rearranged);
    let lines: Vec<_> = diff
        .changes
        .iter()
        .map(|change| (change.left_line, change.right_line))
        .collect();
    assert_eq!(lines, [(Some(3), Some(3)), (None, Some(5))]);
}

#[test]
fn ignored_parts_are_marked_in_the_text() {
    let rules = ignoring(&["$.time", "$.meta"]);
    let diff = diff_with(
        r#"{"time":1,"a":1,"meta":{"x":1,"y":2}}"#,
        r#"{"time":2,"a":1,"meta":{"x":3}}"#,
        &rules,
    );
    assert_eq!(diff.count, 0);
    assert_eq!(diff.left_skipped, [(2, 2), (4, 7)]);
    assert_eq!(diff.right_skipped, [(2, 2), (4, 6)]);
}

#[test]
fn a_path_nobody_can_read_is_reported_and_not_applied() {
    let rules = ignoring(&["time", "$.items[", "$.a[?@.b]", "$.a", "", "header:Date"]);
    let diff = diff_with(r#"{"time":1}"#, r#"{"time":2}"#, &rules);
    assert_eq!(diff.unread, ["time", "$.items[", "$.a[?@.b]"]);
    assert_eq!(diff.count, 1);
    assert!(check("$.items[*]['a b'][0]..id").is_ok());
    assert!(check("time").is_err_and(|why| why.contains('$')));
}

#[test]
fn hidden_values_match_any_text_or_number() {
    let rules = Rules {
        hidden: "****".into(),
        ..Rules::default()
    };
    let left = r#"{"token":"****","link":"https://x.vn/?key=****&page=1","n":1}"#;
    let right = r#"{"token":"moi","link":"https://x.vn/?key=abc&page=1","n":1}"#;
    assert_eq!(diff_with(left, right, &rules).count, 0);
    // A masked number is stored as text in the file.
    let right = r#"{"token":5,"link":"https://x.vn/?key=abc&page=2","n":1}"#;
    assert_eq!(diff_with(left, right, &rules).count, 1);
    assert_eq!(diff_with(right, left, &rules).count, 1);
    assert_eq!(diff(left, right).count, 2);
    let right = r#"{"token":null,"link":"https://x.vn/?key=&page=1","n":1}"#;
    assert_eq!(diff_with(left, right, &rules).count, 1);
}

#[test]
fn text_is_compared_by_line() {
    let diff = diff("một\r\nhai\r\nba\r\n", "một\nHai\nba\nbốn\n");
    assert_eq!(diff.form, Form::Text);
    assert_eq!(found(&diff), ["~  hai > Hai", "+  bốn"]);
    assert_eq!(diff.changes[0].left_line, Some(2));
    assert_eq!(diff.changes[1].left_line, None);
    assert_eq!(diff.changes[1].right_line, Some(4));
}

#[test]
fn broken_json_and_many_values_are_compared_by_line() {
    assert_eq!(diff(r#"{"a":1"#, r#"{"a":1}"#).form, Form::Text);
    let many = diff("{\"a\":1}\n{\"a\":2}\n", "{\"a\":1}\n{\"a\":3}\n");
    assert_eq!(many.form, Form::Text);
    assert_eq!(many.count, 1);
    assert_eq!(diff("", "").count, 0);
    assert_eq!(diff("", "a").count, 1);
}

#[test]
fn long_values_are_cut_in_the_list_but_not_in_the_text() {
    let long = "ấ".repeat(5000);
    let diff = diff(&format!(r#"{{"a":"{long}"}}"#), r#"{"a":""}"#);
    let shown = diff.changes[0].left.as_deref().unwrap_or_default();
    assert!(shown.chars().count() <= 201 && shown.ends_with('…'));
    assert!(diff.left.contains(&long));
}

#[test]
fn deep_json_does_not_crash() {
    let deep = |inner: &str| format!("{}{inner}{}", "[".repeat(900), "]".repeat(900));
    assert_eq!(diff(&deep("1"), &deep("2")).count, 1);
    let deeper = |inner: &str| format!("{}{inner}{}", "[".repeat(9000), "]".repeat(9000));
    assert_eq!(diff(&deeper("1"), &deeper("2")).form, Form::Text);
}

fn records(count: usize, change: impl Fn(usize) -> String) -> String {
    let rows: Vec<_> = (0..count)
        .map(|index| {
            format!(
                r#"{{"id":{index},"name":"Người dùng số {index}","email":"u{index}@example.test","at":"{}"}}"#,
                change(index)
            )
        })
        .collect();
    format!("[{}]", rows.join(","))
}

#[test]
fn ten_megabytes_finish_in_time() {
    let left = records(140_000, |_| "cũ".into());
    let right = records(140_000, |index| match index % 10 {
        0 => "mới".into(),
        _ => "cũ".into(),
    });
    assert!(left.len() > 9_000_000);
    let start = Instant::now();
    let diff = diff(&left, &right);
    assert_eq!(diff.form, Form::Json);
    assert_eq!(diff.count, 14_000);
    assert_eq!(diff.changes.len(), 1000);
    assert!(start.elapsed() < Duration::from_secs(10));
}

#[test]
fn long_lists_where_every_item_changed_are_paired_by_id() {
    let left = records(500, |_| "cũ".into());
    let right = records(501, |_| "mới".into()).replacen(r#""id":0,"#, r#""id":9000,"#, 1);
    for any_order in [false, true] {
        let rules = Rules {
            any_order,
            ..Rules::default()
        };
        // 499 records change one field, the first record is replaced by another, one is added at the end.
        let diff = diff_with(&left, &right, &rules);
        assert!((501..=503).contains(&diff.count), "{}", diff.count);
    }
}

#[test]
fn totally_different_big_lists_finish_in_time() {
    let left = records(60_000, |index| format!("a{index}"));
    let right = records(50_000, |index| format!("b{index}"));
    let start = Instant::now();
    assert!(diff(&left, &right).count >= 50_000);
    let lines = |prefix: &str| -> String {
        (0..200_000)
            .map(|line| format!("{prefix}{line}\n"))
            .collect()
    };
    assert!(
        texts(
            &lines("a"),
            &lines("b"),
            &Rules::default(),
            Duration::from_secs(2)
        )
        .count
            > 0
    );
    assert!(start.elapsed() < Duration::from_secs(20));
}

#[test]
fn out_of_time_falls_back_to_lines_and_says_so() {
    let left = records(20_000, |_| "a".into());
    let right = records(20_000, |_| "b".into());
    let diff = texts(&left, &right, &Rules::default(), Duration::ZERO);
    assert_eq!(diff.form, Form::Text);
    assert!(diff.problem.is_some());
    assert!(diff.count > 0);
}

fn answer<'a>(status: u16, headers: &[(&str, &str)], body: Body<'a>) -> Answer<'a> {
    Answer {
        status,
        headers: headers
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect(),
        body,
    }
}

#[test]
fn whole_responses_compare_status_headers_and_body() {
    let left = answer(
        200,
        &[
            ("Content-Type", "application/json"),
            ("Date", "hôm qua"),
            ("X-Plan", "free"),
            ("X-Old", "1"),
        ],
        Body::Text(r#"{"a":1}"#),
    );
    let right = answer(
        500,
        &[
            ("content-type", "application/json"),
            ("date", "hôm nay"),
            ("x-plan", "pro"),
        ],
        Body::Text(r#"{"a":2}"#),
    );
    let all = answers(&left, &right, &Rules::default(), LIMIT);
    assert!(all.status_changed);
    let headers: Vec<_> = all
        .headers
        .iter()
        .map(|header| (header.name.as_str(), header.kind, header.ignored))
        .collect();
    assert_eq!(
        headers,
        [
            ("Date", ChangeKind::Changed, true),
            ("X-Plan", ChangeKind::Changed, false),
            ("X-Old", ChangeKind::Removed, false),
        ]
    );
    assert_eq!(all.count, 4);
    let quieter = answers(
        &left,
        &right,
        &ignoring(&["header:x-plan", "header:X-Old", "$.a", "status"]),
        LIMIT,
    );
    assert_eq!(quieter.count, 0);
    assert!(!quieter.status_changed);
}

#[test]
fn bytes_are_only_equal_or_not() {
    let make = |body| answer(200, &[], body);
    let count = |left, right| answers(&make(left), &make(right), &Rules::default(), LIMIT).count;
    assert_eq!(count(Body::Bytes(b"\x00\x01"), Body::Bytes(b"\x00\x01")), 0);
    assert_eq!(count(Body::Bytes(b"\x00\x01"), Body::Bytes(b"\x00\x02")), 1);
    assert_eq!(count(Body::Bytes(b"\x00"), Body::Text("a")), 1);
    let unknown = answers(
        &make(Body::Missing),
        &make(Body::Text("a")),
        &Rules::default(),
        LIMIT,
    );
    assert_eq!((unknown.count, unknown.body.form), (0, Form::Missing));
}
