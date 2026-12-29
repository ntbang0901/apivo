use std::sync::atomic::AtomicBool;

use s1post_store::{CsvOptions, JsonOptions, ReadOptions};

use super::{Look, look};
use crate::Cell;

fn looked(name: &str, bytes: &[u8], options: &ReadOptions) -> Result<Look, crate::Trouble> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(name);
    std::fs::write(&path, bytes).unwrap();
    look(&path, options, &AtomicBool::new(false))
}

fn texts(look: &Look) -> Vec<Vec<String>> {
    look.rows
        .iter()
        .map(|row| row.iter().map(Cell::to_text).collect())
        .collect()
}

fn names(look: &Look) -> Vec<&str> {
    look.columns
        .iter()
        .map(|column| column.name.as_str())
        .collect()
}

fn csv_of(look: &Look) -> (String, String) {
    let csv = look.options.csv.clone().unwrap();
    (csv.delimiter.unwrap(), csv.encoding.unwrap())
}

#[test]
fn a_windows_1258_file_with_semicolons_shows_its_vietnamese() {
    // "mã;tên" then "007;Huế": in this code page ế is ê plus a separate acute mark.
    let bytes = b"m\xe3;t\xean\r\n007;Hu\xea\xec\r\n";
    let look = looked("khach.csv", bytes, &ReadOptions::default()).unwrap();
    assert_eq!(csv_of(&look), (";".into(), "windows-1258".into()));
    assert_eq!(texts(&look), [["007", "Huế"]]);
    assert_eq!(look.columns[0].kind, "text");
}

#[test]
fn quotes_tell_an_empty_string_from_no_value_and_ragged_rows_are_counted() {
    let bytes = "\u{feff}a,a,\n\"\",,1\n\"x,\"\"y\"\"\nz\",2,3,4\n";
    let look = looked("a.csv", bytes.as_bytes(), &ReadOptions::default()).unwrap();
    assert_eq!(names(&look), ["a", "a_2", "column_3", "column_4"]);
    assert_eq!(look.rows[0][..2], [Cell::Text(String::new()), Cell::Null]);
    assert_eq!(look.rows[1][0], Cell::Text("x,\"y\"\nz".into()));
    assert_eq!(look.ragged, 1);
    assert_eq!(csv_of(&look).1, "utf-8");
}

#[test]
fn tab_and_pipe_files_and_a_chosen_delimiter_are_read() {
    for (name, text) in [
        ("a.tsv", "a\tb\n1\t2"),
        ("a.csv", "a|b\n1|2"),
        ("a.txt", "a,b\n1,2"),
    ] {
        let look = looked(name, text.as_bytes(), &ReadOptions::default()).unwrap();
        assert_eq!(texts(&look), [["1", "2"]], "{name}");
    }
    let options = ReadOptions {
        csv: Some(CsvOptions {
            delimiter: Some("-".into()),
            header: Some(false),
            ..CsvOptions::default()
        }),
        ..ReadOptions::default()
    };
    let look = looked("a.csv", b"1-2", &options).unwrap();
    assert_eq!(names(&look), ["column_1", "column_2"]);
}

#[test]
fn an_unclosed_quote_is_reported_instead_of_swallowing_the_file() {
    let trouble = looked("a.csv", b"a\n\"abc", &ReadOptions::default()).unwrap_err();
    assert!(trouble.message.contains("quote"), "{trouble}");
}

#[test]
fn json_rows_are_found_wherever_the_array_is() {
    let wanted = [["1", "Huế", "[1,2]"]];
    let row = r#"{"id":1,"addr":{"city":"Huế"},"tags":[1,2]}"#;
    for (name, text) in [
        ("a.json", format!("[{row}]")),
        ("a.ndjson", format!("{row}\n")),
        (
            "a.json",
            format!(r#"{{"meta":[1],"result":{{"items":[{row}]}}}}"#),
        ),
    ] {
        let look = looked(name, text.as_bytes(), &ReadOptions::default()).unwrap();
        assert_eq!(names(&look), ["id", "addr.city", "tags"], "{text}");
        assert_eq!(texts(&look), wanted);
        assert_eq!(look.columns[2].kind, "json");
    }
    let two = format!("{row}\n{row}\n");
    assert_eq!(
        looked("a.json", two.as_bytes(), &ReadOptions::default())
            .unwrap()
            .rows
            .len(),
        2
    );
}

#[test]
fn a_json_path_picks_the_array_and_says_where_one_is_when_it_is_wrong() {
    let text =
        br#"{"result":{"items":[{"a":9007199254740993},{"a":18446744073709551615,"b":true}]}}"#;
    let at = |rows: &str| ReadOptions {
        json: Some(JsonOptions {
            rows: Some(rows.into()),
        }),
        ..ReadOptions::default()
    };
    for path in ["$.result.items", "$['result']['items']", "$..items[*]"] {
        let look = looked("a.json", text, &at(path)).unwrap();
        assert_eq!(look.rows[0][0], Cell::Int(9007199254740993), "{path}");
        assert_eq!(look.rows[1][0].to_text(), "18446744073709551615");
        assert_eq!(names(&look), ["a", "b"]);
    }
    let trouble = looked("a.json", text, &at("$.data")).unwrap_err();
    assert_eq!(
        trouble.message,
        "no array found at $.data. Try: $.result.items"
    );
}

#[test]
fn a_very_wide_object_keeps_the_extra_keys_together() {
    let keys: Vec<String> = (0..2500).map(|at| format!("\"k{at}\":{at}")).collect();
    let text = format!("[{{{}}}]", keys.join(","));
    let look = looked("a.json", text.as_bytes(), &ReadOptions::default()).unwrap();
    assert_eq!(look.columns.len(), 1999);
    assert!(look.rows[0][1998].to_text().contains("\"k2499\":2499"));
}

#[test]
fn broken_and_unknown_files_say_why() {
    for (name, bytes, wanted) in [
        (
            "a.json",
            &b"[{\"a\":1},"[..],
            "the JSON file is invalid at line",
        ),
        ("a.ndjson", b"{}\nx", "line 2"),
        ("a.xlsx", b"not a zip", "could not read the spreadsheet"),
        ("a.xlsx", b"\xd0\xcf\x11\xe0....", "password"),
        ("a.numbers", b"", "Numbers"),
    ] {
        let trouble = looked(name, bytes, &ReadOptions::default()).unwrap_err();
        assert!(trouble.message.contains(wanted), "{name}: {trouble}");
    }
}
