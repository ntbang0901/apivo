//! Expressions in `{{…}}` give the same results as other tools compute.

use std::collections::HashMap;

use s1post_dynamic::expression::{
    Context, Expression, FUNCTIONS, Outcome, Question, Resend, ResponseRef, Source, is_extended,
    uses_of,
};

struct Values(HashMap<&'static str, &'static str>);

impl Context for Values {
    fn variable(&self, name: &str) -> Option<String> {
        self.0.get(name).map(|value| (*value).to_owned())
    }

    fn answer(&self, question: &Question) -> Option<String> {
        (question.name == "Mật khẩu").then(|| "abc".to_owned())
    }

    fn file(&self, path: &str) -> Result<Vec<u8>, String> {
        match path {
            "./a.txt" => Ok(b"abc".to_vec()),
            "./a.bin" => Ok(vec![0xff, 0x00]),
            _ => Err("there is no such file".to_owned()),
        }
    }

    fn response(&self, wanted: &ResponseRef) -> Result<Option<String>, String> {
        Ok(Some(format!("{} {}", wanted.request, wanted.path)))
    }
}

fn run(text: &str) -> Outcome {
    let values = Values(HashMap::from([
        ("tên", "abc"),
        ("khóa", "key"),
        ("câu", "The quick brown fox jumps over the lazy dog"),
        ("dấu", " Xin chào & tạm biệt "),
        ("lúc", "1767225600"),
        ("mili", "1767225600123"),
        ("iso", "2026-01-01T00:00:00Z"),
        ("trống", ""),
    ]));
    Expression::parse(text).unwrap().unwrap().evaluate(&values)
}

fn value(text: &str) -> String {
    match run(text) {
        Outcome::Value(value) => value,
        other => panic!("{text}: {other:?}"),
    }
}

fn failure(text: &str) -> String {
    match run(text) {
        Outcome::Failed(reason) => reason,
        other => panic!("{text}: {other:?}"),
    }
}

#[test]
fn hashes_match_well_known_answers() {
    for (text, expected) in [
        ("tên | base64", "YWJj"),
        ("tên|md5", "900150983cd24fb0d6963f7d28e17f72"),
        ("tên | sha1", "a9993e364706816aba3e25717850c26c9cd0d89d"),
        (
            "tên | sha256",
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        ),
        (
            "tên | sha256 | base64",
            "ungWv48Bz+pBQUDeXa4iI7ADYaOWF3qctBD/YfIAFa0=",
        ),
        (
            "tên | sha256 | base64Url",
            "ungWv48Bz-pBQUDeXa4iI7ADYaOWF3qctBD_YfIAFa0",
        ),
        ("tên | hex", "616263"),
        ("câu | hmacMd5(khóa)", "80070713463e7749b90c2dc24911e275"),
        (
            "câu | hmacSha1('key') | hex",
            "de7c9b85b8b78aa6bc8a7a36f70a90701c9db4d9",
        ),
        (
            "câu | hmacSha256(khóa) | hex",
            "f7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8",
        ),
    ] {
        assert_eq!(value(text), expected, "{text}");
    }
    assert!(value("tên | sha512").starts_with("ddaf35a193617abacc417349ae204131"));
}

#[test]
fn text_functions_keep_vietnamese_whole() {
    assert_eq!(value("dấu | trim | upper"), "XIN CHÀO & TẠM BIỆT");
    assert_eq!(
        value("dấu | trim | url"),
        "Xin%20ch%C3%A0o%20%26%20t%E1%BA%A1m%20bi%E1%BB%87t"
    );
    assert_eq!(value("dấu | url | unurl"), " Xin chào & tạm biệt ");
    assert_eq!(value("dấu | base64 | unbase64"), " Xin chào & tạm biệt ");
    assert_eq!(value("dấu | trim | json"), "\"Xin chào & tạm biệt\"");
    assert_eq!(value("trống | base64"), "");
}

#[test]
fn dates_follow_the_pattern_and_the_zone() {
    for name in ["lúc", "mili", "iso"] {
        assert_eq!(
            value(&format!("{name} | date('YYYY-MM-DD HH:mm', 'UTC')")),
            "2026-01-01 00:00"
        );
        assert_eq!(
            value(&format!("{name} | date('D/M/YY [lúc] h:mm A Z', '+07:00')")),
            "1/1/26 lúc 7:00 AM +07:00"
        );
    }
    assert_eq!(
        value("mili | date('X x SSS', 'UTC')"),
        "1767225600 1767225600123 123"
    );
    assert!(failure("tên | date('YYYY')").contains("is not a time"));
    assert!(failure("lúc | date('YYYY', 'Sao Hỏa')").contains("Sao Hỏa"));
}

#[test]
fn files_are_read_as_bytes() {
    assert_eq!(value("$file('./a.txt')"), "abc");
    assert_eq!(value("$file(\"./a.bin\") | base64"), "/wA=");
    assert!(failure("$file('./a.bin')").contains("is not text"));
    assert_eq!(failure("$file('./b.txt')"), "there is no such file");
}

#[test]
fn a_response_is_named_by_request_and_path() {
    let read = |text: &str| match Expression::parse(text).unwrap().unwrap().source {
        Source::Response(wanted) => wanted,
        other => panic!("{other:?}"),
    };
    let wanted = read("$response('Đăng nhập', '$.a[?(@.b == \"x|y\")].token', '15m')");
    assert_eq!(wanted.request, "Đăng nhập");
    assert_eq!(wanted.path, "$.a[?(@.b == \"x|y\")].token");
    assert_eq!(wanted.resend, Resend::Older(900));
    assert_eq!(read("$response('A')").path, "");
    assert_eq!(read("$response('A', '', 'auto')").resend, Resend::Missing);
    assert_eq!(read("$response('A', '', 'always')").resend, Resend::Always);
    assert_eq!(read("$response('It\\'s')").request, "It's");
    assert_eq!(value("$response('A', 'b') | upper"), "A B");
}

#[test]
fn a_question_carries_its_choices() {
    let ask = |text: &str| match Expression::parse(text).unwrap().unwrap() {
        Expression {
            source: Source::Question(question),
            calls,
        } => (question, calls.len()),
        other => panic!("{other:?}"),
    };
    let (question, _) = ask("?Mã OTP");
    assert_eq!(question.name, "Mã OTP");
    assert_eq!(question.default, None);
    let (question, _) = ask("?Mã = 123=456");
    assert_eq!(
        (question.name.as_str(), question.default.as_deref()),
        ("Mã", Some("123=456"))
    );
    let (question, calls) = ask("?Kho|HN|SG");
    assert_eq!((question.options.join(","), calls), ("HN,SG".to_owned(), 0));
    // A choice named like a function stays a choice when written without spaces.
    let (question, calls) = ask("?Kiểu băm|md5|sha1");
    assert_eq!(
        (question.options.join(","), calls),
        ("md5,sha1".to_owned(), 0)
    );
    let (question, calls) = ask("?*Mật khẩu | sha256 | hex");
    assert!(question.masked && question.options.is_empty());
    assert_eq!(calls, 2);
    assert_eq!(ask("?Today's code").0.name, "Today's code");
    assert_eq!(value("?*Mật khẩu | base64"), "YWJj");
}

#[test]
fn ordinary_names_are_left_alone() {
    for name in [
        "tên", "a.b", "$guid", "env:HOME", "a|", "|a", "a | b c", "a|b/c", "?", "$file", " x ",
    ] {
        assert!(Expression::parse(name).is_none(), "{name}");
        assert!(!is_extended(name), "{name}");
    }
    assert!(is_extended("a | base64") && is_extended("?a"));
}

#[test]
fn says_what_is_wrong() {
    let error = |text: &str| Expression::parse(text).unwrap().unwrap_err();
    assert_eq!(error("a | sha265"), "there is no function named sha265");
    assert_eq!(
        error("a | hmacSha256"),
        "write the function hmacSha256 as hmacSha256(key)"
    );
    assert_eq!(
        error("a | base64(x)"),
        "the function base64 takes nothing in parentheses"
    );
    assert!(error("$file(a)").contains("in quotes"));
    assert!(error("$file('a)").contains("closing quote"));
    assert!(error("$response('A', 'b', 'mai')").contains("mai"));
    assert!(error("$response()").contains("$response('Request name'"));
    assert!(failure("tên | hmacSha256(trống)").contains("the key is empty"));
    assert!(failure("dấu | unbase64").contains("is not Base64"));
}

#[test]
fn a_missing_part_makes_the_whole_missing() {
    for text in ["lạ | base64", "tên | hmacSha1(lạ)", "?Mã OTP"] {
        assert_eq!(run(text), Outcome::Missing, "{text}");
    }
}

#[test]
fn every_function_can_be_suggested() {
    for function in FUNCTIONS {
        assert!(!function.about.is_empty(), "{}", function.name);
        assert!(Expression::parse(&format!("a | {}('x')", function.name)).is_some());
    }
}

#[test]
fn finds_every_place_that_names_a_variable() {
    let marked = |text: &str| {
        let found = uses_of(text, "khóa").into_iter();
        found.map(|range| range.start).collect::<Vec<_>>()
    };
    assert_eq!(marked("khóa"), [0]);
    assert_eq!(marked("khóa | hmacSha256( khóa ) | hex"), [0, 20]);
    assert_eq!(marked("a | hmacSha256('khóa')"), Vec::<usize>::new());
    assert_eq!(marked("a|khóa"), Vec::<usize>::new());
    assert_eq!(marked("?khóa"), Vec::<usize>::new());
}
