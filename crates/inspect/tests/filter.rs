use std::time::{Duration, Instant};

use s1post_inspect::{BadExpression, Origins, jq, jsonpath};

const BOOKS: &str = r#"{"total": 3, "items": [
  {"id": 9007199254740993, "title": "Số đỏ", "price": 12.50, "tags": ["cũ"]},
  {"id": 9007199254740992, "title": "Tắt đèn", "price": 8, "tags": []},
  {"id": 3, "title": "Dế Mèn 🦗", "price": 1E+2}
], "tác giả": {"tên": "Tô Hoài"}}"#;

const LIMIT: Duration = Duration::from_secs(5);

fn path(expression: &str) -> (String, usize) {
    let found = jsonpath::filter(BOOKS, expression, LIMIT).unwrap();
    (found.text, found.count)
}

fn run(program: &str) -> (String, usize) {
    let found = jq::filter(BOOKS, program, LIMIT).unwrap();
    (found.text, found.count)
}

#[test]
fn a_path_to_one_place_gives_the_value_itself() {
    assert_eq!(path("$.items[0].title"), ("\"Số đỏ\"".into(), 1));
    assert_eq!(path("$['tác giả'].tên"), ("\"Tô Hoài\"".into(), 1));
    assert_eq!(path("$.items[-1].price"), ("1E+2".into(), 1));
}

#[test]
fn many_results_make_a_list_and_keep_how_numbers_were_written() {
    assert_eq!(path("$..price"), ("[12.50,\n8,\n1E+2]".into(), 3));
    assert_eq!(path("$.items[*].tags"), ("[[\"cũ\"],\n[]]".into(), 2));
    assert_eq!(path("$.nope"), ("[]".into(), 0));
    assert_eq!(path("$.items[?@.nope]"), ("[]".into(), 0));
}

#[test]
fn conditions_compare_numbers_and_text() {
    assert_eq!(path("$.items[?(@.price > 10)].id").1, 2);
    assert_eq!(path("$.items[?@.title == 'Tắt đèn'].price").0, "[8]");
    assert_eq!(path("$.items[?@.price == 100].id").0, "[3]");
    assert_eq!(path("$.items[?search(@.title, 'M.n')].id").0, "[3]");
}

#[test]
fn results_know_where_they_came_from() {
    let found = jsonpath::filter(BOOKS, "$.items[*].title", LIMIT).unwrap();
    let Some(Origins::List(places)) = found.origins else {
        panic!("it must be a list");
    };
    assert!(BOOKS[places[1]..].starts_with("\"Tắt đèn\""));
    let found = jsonpath::filter(BOOKS, "$.total", LIMIT).unwrap();
    assert_eq!(found.origins, Some(Origins::One(BOOKS.find('3').unwrap())));
}

#[test]
fn a_wrong_path_says_where() {
    let fails = |text: &str| jsonpath::filter(BOOKS, text, LIMIT).unwrap_err();
    assert_eq!(fails("$.items[").at, Some(8));
    assert_eq!(fails("$.items[?@.a = 1]").at, Some(13));
    assert_eq!(fails("items[").at, Some(6));
    assert_eq!(fails("@.items").at, Some(0));
}

#[test]
fn the_dollar_sign_can_be_left_out() {
    assert_eq!(path("items[1].title"), ("\"Tắt đèn\"".into(), 1));
    assert_eq!(path("items[?@.price > 10].id").1, 2);
    assert_eq!(path(".total"), ("3".into(), 1));
    assert_eq!(path("['tác giả'].tên"), ("\"Tô Hoài\"".into(), 1));
}

#[test]
fn jq_programs_give_one_result_per_line() {
    assert_eq!(run(".total"), ("3".into(), 1));
    assert_eq!(
        run(".items[] | {title, price}"),
        (
            "{\"title\":\"Số đỏ\",\"price\":12.50}\n{\"title\":\"Tắt đèn\",\"price\":8}\n{\"title\":\"Dế Mèn 🦗\",\"price\":1E+2}"
                .into(),
            3
        )
    );
    assert_eq!(run(".items[0].id").0, "9007199254740993");
    assert_eq!(
        run("[.items[] | select(.price > 10) | .id] | length").0,
        "2"
    );
    assert_eq!(
        run(".items | map(.title | ascii_downcase) | first").0,
        "\"số đỏ\""
    );
    assert_eq!(run("del(.items) | keys").0, "[\"total\",\"tác giả\"]");
    assert_eq!(run(".items |= length | .items").0, "3");
    assert_eq!(run("[limit(3; range(10))]").0, "[0,1,2]");
    assert_eq!(run("\"\\(.total + 1) cuốn\"").0, "\"4 cuốn\"");
    assert_eq!(run("def f(x): x * 2; f(.total)").0, "6");
    assert_eq!(run("empty"), (String::new(), 0));
}

#[test]
fn a_wrong_program_says_where() {
    let fails = |text: &str| jq::filter(BOOKS, text, LIMIT).unwrap_err();
    let at = |at, message: &str| BadExpression {
        at: Some(at),
        message: message.into(),
    };
    assert_eq!(fails(".items["), at(7, "a ] is missing here"));
    assert_eq!(fails(".items | têm"), at(10, "unexpected character"));
    assert_eq!(
        fails(".items | tem(1)"),
        at(9, "jq has no function tem with this number of arguments")
    );
    assert_eq!(fails(".a |").at, Some(4));
    assert!(fails(".total | .[0]").message.starts_with("jq says: "));
}

#[test]
fn endless_programs_are_stopped() {
    let limit = Duration::from_millis(150);
    for program in [
        "def f: f; f",
        "def f: 1 + f; f",
        "[range(infinite)]",
        "last(range(infinite))",
        "[repeat(1)]",
        "until(false; .)",
        "reduce repeat(1) as $x (0; . + $x)",
        "\"x\" | until(false; . + .)",
        "[recurse(1)] | length",
        "def f: try f catch f; f",
        "label $out | foreach repeat(1) as $x (0; .; empty)",
        "range(0; 1; 0)",
        "[limit(infinite; repeat(1))]",
        "while(true; .)",
    ] {
        let start = Instant::now();
        let error = jq::filter("{}", program, limit).unwrap_err();
        assert!(error.message.contains("stopped"), "{program}: {error:?}");
        // Unwinding a full stack takes over a second in a debug build, much longer on a busy machine.
        assert!(start.elapsed() < Duration::from_secs(30), "{program}");
    }
}

#[test]
fn a_program_cannot_close_the_app() {
    for program in ["halt", "halt_error", "1, halt(3)"] {
        let error = jq::filter("{}", program, LIMIT).unwrap_err();
        assert!(error.message.contains("halt"), "{program}: {error:?}");
    }
}

#[test]
fn values_that_only_grow_are_stopped() {
    for program in [
        "\"ab\" * 1000000000000",
        "1000000000000 * \"ab\"",
        "def f: \"\\(.)\\(.)\" | f; \"ab\" | f",
        "\"x\" | until(false; . += .)",
        "{a: \"x\"} | until(false; .a += .a)",
        "until(false; [.])",
        "until(false; {a: 1, b: .})",
        "until(false; .a = .)",
        "reduce range(60) as $x (1; [., .])",
    ] {
        let start = Instant::now();
        let error = jq::filter("{}", program, LIMIT).unwrap_err();
        assert!(error.message.contains("stopped"), "{program}: {error:?}");
        assert!(start.elapsed() < Duration::from_secs(30), "{program}");
    }
}

#[test]
fn guarded_programs_still_give_what_jq_gives() {
    assert_eq!(run("[(1, 2) * (3, 4)]").0, "[3,4,6,8]");
    assert_eq!(run("\"ab\" * 2").0, "\"abab\"");
    assert_eq!(run("\"ab\" * 0").0, "null");
    assert_eq!(
        run("{\"total\"}, {total}").0,
        "{\"total\":3}\n{\"total\":3}"
    );
    assert_eq!(run("{\"n\\(.total)\": 1}").0, "{\"n3\":1}");
    assert_eq!(run(".total += 1 | .total").0, "4");
    assert_eq!(run(".total *= (2, 3) | .total").0, "6\n9");
    assert_eq!(
        run("[.items[].tags | arrays += [\"mới\"]]").0,
        "[[\"cũ\",\"mới\"],[\"mới\"],null]"
    );
    assert_eq!(
        run("reduce .items[] as $x ({}; .[$x.title] = $x.price)").1,
        1
    );
}

#[test]
fn an_error_does_not_repeat_the_whole_response() {
    let text = format!("[{}1]", "{\"tên\":\"Dế Mèn\"},".repeat(1000));
    let message = jq::filter(&text, ".foo", LIMIT).unwrap_err().message;
    assert!(message.chars().count() < 300, "{message}");
    assert!(message.starts_with("jq says: cannot index [{\"tên\":\"Dế Mèn\"}"));
    assert!(
        message.contains('…') && message.ends_with("with \"foo\""),
        "{message}"
    );
}

#[test]
fn values_nested_too_deep_are_refused() {
    let text = "[".repeat(2_000_000) + &"]".repeat(2_000_000);
    let message = "this content is nested too deeply to be filtered";
    assert_eq!(jq::filter(&text, ".", LIMIT).unwrap_err().message, message);
    let error = jsonpath::filter(&text, "$", LIMIT).unwrap_err();
    assert_eq!(error.message, message);
}

#[test]
fn many_values_in_a_row_are_filtered_one_by_one() {
    let lines = "{\"a\":1}\n{\"a\":\"hai\"}\n\n{\"b\":3}\n";
    let found = jq::filter(lines, ".a", LIMIT).unwrap();
    assert_eq!((&*found.text, found.count), ("1\n\"hai\"\nnull", 3));
    let error = jsonpath::filter(lines, "$.a", LIMIT).unwrap_err();
    assert!(error.message.contains("jq"), "{error:?}");
}

#[test]
fn a_path_that_costs_too_much_is_stopped() {
    let text = format!("[{}1]", "[1,2,3],".repeat(20_000));
    let error = jsonpath::filter(&text, "$..[?$..[?@ > 5]]", Duration::from_millis(300));
    assert!(error.unwrap_err().message.contains("stopped"));
}

#[test]
fn long_loops_that_do_end_are_fine() {
    assert_eq!(run("0 | until(. > 200000; . + 1)").0, "200001");
    assert_eq!(
        run("reduce range(100000) as $x (0; . + $x)").0,
        "4999950000"
    );
    assert_eq!(run("last(range(300000))").0, "299999");
}

#[test]
fn text_that_is_not_json_cannot_be_filtered() {
    assert_eq!(jsonpath::filter("<a/>", "$", LIMIT).unwrap_err().at, None);
    assert_eq!(jq::filter("<a/>", ".", LIMIT).unwrap_err().at, None);
}
