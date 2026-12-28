use std::path::Path;

use s1post_core::{Scope, value_to_text};
use s1post_model::{RowFormat, parse_rows, uneven_lines};
use serde_json::{Value, json};

fn pairs(rows: &[Scope]) -> Value {
    rows.iter()
        .map(|row| {
            row.values
                .iter()
                .map(|v| json!([v.key, v.value]))
                .collect::<Value>()
        })
        .collect()
}

/// An integer and a float of the same value are one, because the JavaScript side has one number type.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        _ => a == b,
    }
}

#[test]
fn reads_data_files_like_newman() {
    let data: Value = serde_json::from_str(include_str!("fixtures/rows.json")).unwrap();
    let mut wrong = vec![];
    for case in data["cases"].as_array().unwrap() {
        let format = if case["format"] == "csv" {
            RowFormat::Csv
        } else {
            RowFormat::Json
        };
        let got = match parse_rows(case["input"].as_str().unwrap().as_bytes(), format) {
            Ok(rows) => pairs(&rows),
            Err(_) => json!("error"),
        };
        let want = match (&case["s1post"], &case["newman"]) {
            (Value::Object(own), _) => {
                assert!(own["reason"].is_string());
                own["rows"].clone()
            }
            (_, newman) if newman["error"].is_string() => json!("error"),
            // With no rows the reference still runs one iteration, with empty data.
            (_, newman) if newman["rows"] == json!([[]]) && got == json!([]) => got.clone(),
            (_, newman) => newman["rows"].clone(),
        };
        if !same(&got, &want) {
            wrong.push(format!("{}\n  got:  {got}\n  want: {want}", case["name"]));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn whole_numbers_print_without_a_decimal_point() {
    let rows = parse_rows(b"a,b,c\n5.,1e3,12345678901234567890\n", RowFormat::Csv).unwrap();
    let texts: Vec<_> = rows[0]
        .values
        .iter()
        .map(|v| s1post_core::value_to_text(&v.value))
        .collect();
    assert_eq!(texts, ["5", "1000", "12345678901234567890"]);
}

#[test]
fn lines_with_a_wrong_number_of_cells_are_found() {
    let lines = |text: &str| uneven_lines(text.as_bytes()).unwrap();
    assert!(lines("a,b\n1,2\n\"3\n4\",5\n").is_empty());
    assert_eq!(lines("a,b\n1,\"2\n3\"\n4\n\n5,6\n7,8,9"), [4, 5, 7]);
    assert!(lines("").is_empty());
}

#[test]
fn reads_utf16_files() {
    let utf16 = |text: &str, big: bool| -> Vec<u8> {
        "\u{feff}"
            .chars()
            .chain(text.chars())
            .collect::<String>()
            .encode_utf16()
            .flat_map(|unit| {
                if big {
                    unit.to_be_bytes()
                } else {
                    unit.to_le_bytes()
                }
            })
            .collect()
    };
    for big in [true, false] {
        let rows = parse_rows(&utf16("tên\nviệt 😀\n", big), RowFormat::Csv).unwrap();
        assert_eq!(pairs(&rows), json!([[["tên", "việt 😀"]]]));
        // Drop the two BOM bytes at the start.
        let rows = parse_rows(&utf16("ten\nviệt 😀\n", big)[2..], RowFormat::Csv).unwrap();
        assert_eq!(pairs(&rows), json!([[["ten", "việt 😀"]]]));
    }
}

#[test]
fn errors_say_where_without_showing_the_data() {
    let error = |text: &[u8], format| parse_rows(text, format).unwrap_err().to_string();
    let quote = error(b"a\n1\n\"bimat", RowFormat::Csv);
    assert!(
        quote.contains("line 3") && !quote.contains("bimat"),
        "{quote}"
    );
    let after_long_cell = error(b"a\n\"1\n2\n3\"\n\"bimat", RowFormat::Csv);
    assert!(after_long_cell.contains("line 5"), "{after_long_cell}");
    assert!(error(b"[{\"a\":1},\"bimat\"]", RowFormat::Json).contains("element 2"));
    assert!(error(b"a\n\xff\xe9\n", RowFormat::Csv).contains("UTF-8"));
}

/// Python's `json.dumps` and pandas write integers as `10.0`; the reference sends `10`.
#[test]
fn whole_numbers_have_no_decimal_point() {
    let text = r#"[{"id": 10.0, "big": 1e3, "zero": -0.0, "price": 10.50, "list": [1.0, {"x": 2.0}], "text": "1.0"}]"#;
    let rows = parse_rows(text.as_bytes(), RowFormat::Json).unwrap();
    let shown = |key: &str| value_to_text(rows[0].get(key).unwrap());
    assert_eq!(
        ["id", "big", "zero", "price", "list", "text"].map(shown),
        ["10", "1000", "0", "10.5", r#"[1,{"x":2}]"#, "1.0"]
    );
}

#[test]
fn blanks_after_the_last_row_are_not_a_row() {
    for (text, count) in [("v\n1\n ", 1), ("v\n1\n \t", 1), (" ", 0), ("v\n1\n \n", 2)] {
        let rows = parse_rows(text.as_bytes(), RowFormat::Csv).unwrap();
        assert_eq!(rows.len(), count, "{text:?}");
    }
}

/// A 20-digit SIM serial number: turned into a number it loses its last digits.
#[test]
fn integers_too_long_for_a_number_stay_text() {
    let text = "a,b,c\n89840480001234567890,-12345678901234567890,18446744073709551615";
    let rows = parse_rows(text.as_bytes(), RowFormat::Csv).unwrap();
    let shown = |key: &str| value_to_text(rows[0].get(key).unwrap());
    assert_eq!(
        ["a", "b", "c"].map(shown),
        [
            "89840480001234567890",
            "-12345678901234567890",
            "18446744073709551615"
        ]
    );
}

#[test]
fn the_format_follows_the_content_then_the_extension() {
    for (name, text, format) in [
        ("a.csv", " [{\"a\": 1}]", RowFormat::Json),
        ("a.csv", "[a],b\n1,2", RowFormat::Csv),
        ("a.json", "a,b", RowFormat::Csv),
        ("a.json", "[{", RowFormat::Json),
        ("a", "\u{feff} [{}]", RowFormat::Json),
        ("a.txt", "a,b\n1,2", RowFormat::Csv),
    ] {
        let found = RowFormat::guess(Path::new(name), text.as_bytes());
        assert_eq!(found, format, "{name}");
    }
}
