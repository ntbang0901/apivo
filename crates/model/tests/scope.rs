use std::time::{Duration, SystemTime};

use s1post_core::{Scope, Variable};
use s1post_model::{ScopeFile, parse_dotenv, parse_scope, scope_to_value};
use serde_json::{Value, json};

fn read(value: Value) -> Scope {
    parse_scope(value.to_string().as_bytes()).unwrap()
}

#[test]
fn reads_the_four_shapes_of_a_scope_file() {
    let values = json!([
        {"key": "a", "value": "1", "type": "secret", "enabled": true},
        {"key": "b", "value": "2", "type": "default", "enabled": false},
        {"key": "c", "value": 3, "disabled": true}
    ]);
    let exported = json!({"id": "e1", "name": "Dev", "values": values,
        "_postman_variable_scope": "environment", "_postman_exported_at": "2026-01-09T02:24:30.690Z"});
    let scope = read(exported.clone());
    assert_eq!(
        (scope.id.as_deref(), scope.name.as_deref()),
        (Some("e1"), Some("Dev"))
    );
    let flags: Vec<_> = scope
        .values
        .iter()
        .map(|v| (v.key.as_str(), v.disabled))
        .collect();
    assert_eq!(flags, [("a", false), ("b", true), ("c", true)]);
    assert_eq!(scope.values[0].kind.as_deref(), Some("secret"));
    assert_eq!(scope.values[2].value, json!(3));

    assert_eq!(read(json!({ "environment": exported })), scope);
    assert_eq!(read(json!({ "globals": exported })), scope);
    assert_eq!(read(values).values, scope.values);
    assert_eq!(read(json!([])), Scope::default());

    let map = read(json!({"a": "1", "values": "x", "n": 5, "o": {"k": null}}));
    assert_eq!(map.values.len(), 4);
    assert_eq!(map.get("values"), Some(&json!("x")));
    assert_eq!(map.get("n"), Some(&json!(5)));
}

#[test]
fn a_postman_file_without_a_list_of_values_does_not_turn_its_own_keys_into_variables() {
    for (file, names) in [
        (json!({"id": "x", "name": "E"}), vec![]),
        (json!({"id": "x", "name": "E", "values": null}), vec![]),
        (json!({"name": "E", "values": {"a": "1"}}), vec!["a"]),
    ] {
        let scope = read(file);
        assert_eq!(scope.name.as_deref(), Some("E"));
        let found: Vec<_> = scope.values.iter().map(|v| v.key.as_str()).collect();
        assert_eq!(found, names);
    }
    let plain = read(json!({"name": "An", "tuổi": 5}));
    assert_eq!(plain.get("name"), Some(&json!("An")));
}

#[test]
fn reads_scope_files_with_a_byte_order_mark() {
    let text = "\u{feff}{\"values\":[{\"key\":\"tên\",\"value\":\"việt\"}]}";
    assert_eq!(
        parse_scope(text.as_bytes()).unwrap().get("tên"),
        Some(&json!("việt"))
    );
    let utf16: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
    assert_eq!(
        parse_scope(&utf16).unwrap().get("tên"),
        Some(&json!("việt"))
    );
}

#[test]
fn explains_wrong_scope_files() {
    let error = |text: &str| parse_scope(text.as_bytes()).unwrap_err().to_string();
    assert!(error(r#"{"info": {"name": "c"}, "item": []}"#).contains("collection"));
    assert!(error("5").contains("environment"));
    assert!(error("").contains("empty"));
}

#[test]
fn writes_a_file_postman_can_import() {
    let mut scope = Scope {
        id: Some("e1".into()),
        name: Some("Dev".into()),
        values: vec![Variable::new("a", "1"), Variable::new("b", "2")],
        ..Scope::default()
    };
    scope.values[0].kind = Some("secret".into());
    scope.values[1].disabled = true;
    let at = SystemTime::UNIX_EPOCH + Duration::from_millis(1_709_210_096_007);
    let value = scope_to_value(&scope, ScopeFile::Environment, at);
    assert_eq!(
        value["values"],
        json!([
            {"key": "a", "value": "1", "type": "secret", "enabled": true},
            {"key": "b", "value": "2", "type": "default", "enabled": false}
        ])
    );
    assert_eq!(value["_postman_variable_scope"], json!("environment"));
    assert_eq!(
        value["_postman_exported_at"],
        json!("2024-02-29T12:34:56.007Z")
    );
    assert_eq!(read(value), scope);

    let globals = scope_to_value(
        &Scope::default(),
        ScopeFile::Globals,
        SystemTime::UNIX_EPOCH,
    );
    assert_eq!(globals["name"], json!("Globals"));
    assert_eq!(globals["_postman_variable_scope"], json!("globals"));
    assert_eq!(
        globals["_postman_exported_at"],
        json!("1970-01-01T00:00:00.000Z")
    );
}

#[test]
fn unknown_keys_survive_in_a_scope_file() {
    let source = json!({
        "id": "e1", "name": "Dev", "description": "môi trường thử", "color": {"light": "red"},
        "values": [
            {"key": "a", "value": "1", "type": "default", "enabled": true, "description": "biến a"},
            {"key": "a", "value": "2", "type": "secret", "enabled": false, "x": {"y": [1]}}
        ],
        "_postman_variable_scope": "environment",
        "_postman_exported_at": "1970-01-01T00:00:00.000Z",
        "_postman_exported_using": concat!("s1post/", env!("CARGO_PKG_VERSION"))
    });
    let scope = read(source.clone());
    let written = scope_to_value(&scope, ScopeFile::Environment, SystemTime::UNIX_EPOCH);
    assert_eq!(written, source);
}

#[test]
fn reads_dotenv_files() {
    let text = concat!(
        "\u{feff}# chú thích\r\n",
        "A=1\r\n",
        "\n",
        "export B = hai từ  # ghi chú\n",
        "URL=http://h.com/#neo\n",
        "COLOR=#fff\n",
        "EMPTY=\n",
        "ONLY_COMMENT= # gì đó\n",
        "D=\"dòng 1\r\ndòng 2\\n\\t\\\"x\\\" \\\\ \\d # còn\" # hết\n",
        "S='thô \\n \"x\"'\n",
        "T=`a'b\"c`\n",
        "Q=it's\n",
        "EQ=a=b==\n",
        "  tên.có-dấu = v \n",
        "export CHI_KHAI_BAO\n",
        "A=2",
    );
    let got = parse_dotenv(text).unwrap();
    let want = [
        ("A", "1"),
        ("B", "hai từ"),
        ("URL", "http://h.com/#neo"),
        ("COLOR", "#fff"),
        ("EMPTY", ""),
        ("ONLY_COMMENT", ""),
        ("D", "dòng 1\ndòng 2\n\t\"x\" \\ \\d # còn"),
        ("S", "thô \\n \"x\""),
        ("T", "a'b\"c"),
        ("Q", "it's"),
        ("EQ", "a=b=="),
        ("tên.có-dấu", "v"),
        ("A", "2"),
    ];
    assert_eq!(got, want.map(|(k, v)| (k.to_owned(), v.to_owned())));
}

#[test]
fn dotenv_errors_name_the_line_but_not_the_value() {
    for (text, line) in [
        ("A=1\nbimat\n", "line 2"),
        ("A=\"x\ny\"\n=bimat", "line 3"),
        ("\nA=\"bimat", "line 2"),
        ("A='x' bimat", "line 1"),
        ("A B=bimat", "line 1"),
    ] {
        let error = parse_dotenv(text).unwrap_err().to_string();
        assert!(
            error.contains(line) && !error.contains("bimat"),
            "{text}: {error}"
        );
    }
}

#[test]
fn a_variable_without_a_value_is_blank() {
    let scope = read(json!({"values": [{"key": "thiếu"}, {"key": "null", "value": null}]}));
    assert_eq!(scope.get("thiếu"), Some(&json!("")));
    assert_eq!(scope.get("null"), Some(&Value::Null));
}

#[test]
fn whole_numbers_have_no_decimal_point() {
    let scope = parse_scope(br#"{"values": [{"key": "id", "value": 10.0}]}"#).unwrap();
    assert_eq!(scope.get("id"), Some(&json!(10)));
}

#[test]
fn a_long_dotenv_file_stays_fast() {
    let text = "KHOA=\"giá trị\"\n".repeat(40_000);
    let start = std::time::Instant::now();
    assert_eq!(parse_dotenv(&text).unwrap().len(), 40_000);
    let took = start.elapsed();
    assert!(took < Duration::from_secs(5), "{took:?}");
}
