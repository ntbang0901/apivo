use super::*;
use crate::{Cell, TroubleKind};

fn bound(sql: &str, params: &[Cell]) -> Bound {
    let variable = |name: &str| match name {
        "city" => Some("Huế".to_owned()),
        "evil" => Some("'; DROP TABLE x --".to_owned()),
        "code" => Some("007".to_owned()),
        "n" => Some("42".to_owned()),
        "table" => Some("a\"b".to_owned()),
        _ => None,
    };
    bind(sql, params, &variable, Dialect::Sqlite).unwrap()
}

#[test]
fn a_variable_outside_quotes_becomes_a_parameter_and_inside_quotes_is_escaped() {
    for (sql, expected, params) in [
        (
            "SELECT {{city}}",
            "SELECT ?1",
            vec![Cell::Text("Huế".into())],
        ),
        ("SELECT {{ n }}", "SELECT ?1", vec![Cell::Int(42)]),
        (
            "SELECT {{code}}",
            "SELECT ?1",
            vec![Cell::Text("007".into())],
        ),
        (
            "SELECT {{evil}}",
            "SELECT ?1",
            vec![Cell::Text("'; DROP TABLE x --".into())],
        ),
        ("SELECT '{{evil}}'", "SELECT '''; DROP TABLE x --'", vec![]),
        ("SELECT 'a {{n}} b {{city}}'", "SELECT 'a 42 b Huế'", vec![]),
        (
            "SELECT * FROM \"{{table}}\"",
            "SELECT * FROM \"a\"\"b\"",
            vec![],
        ),
        ("SELECT 1 -- {{nobody}}", "SELECT 1 -- {{nobody}}", vec![]),
        (
            "SELECT 1 /* {{nobody}} ? */",
            "SELECT 1 /* {{nobody}} ? */",
            vec![],
        ),
    ] {
        let bound = bound(sql, &[]);
        assert_eq!(
            (bound.sql.as_str(), bound.params),
            (expected, params),
            "{sql}"
        );
    }
}

#[test]
fn placeholders_are_numbered_and_must_match_what_was_given() {
    let one = Cell::Int(1);
    let two = Cell::Int(2);
    let filled = bound("SELECT ?, '?', ? WHERE {{n}}", &[one.clone(), two.clone()]);
    assert_eq!(filled.sql, "SELECT ?1, '?', ?2 WHERE ?3");
    assert_eq!(
        bound("SELECT $2, $1, $2", &[one.clone(), two.clone()]).sql,
        "SELECT ?2, ?1, ?2"
    );
    let none = |_: &str| None;
    for (sql, params, message) in [
        (
            "SELECT ?, ?",
            vec![one.clone()],
            "this query needs 2 parameters but got only 1",
        ),
        (
            "SELECT 1",
            vec![one.clone()],
            "this query needs 0 parameters but got 1",
        ),
        (
            "SELECT ?, $1",
            vec![one],
            "a query can use only one parameter style: `?` or `$1`",
        ),
        ("SELECT {{ai}}", vec![], "no variable named ai"),
    ] {
        let trouble = bind(sql, &params, &none, Dialect::Sqlite).unwrap_err();
        assert_eq!(trouble.message, message, "{sql}");
    }
}

#[test]
fn a_vault_item_is_refused_however_it_gets_into_the_statement() {
    let variable = |name: &str| (name == "khoa").then(|| "{{vault:khoa}}".to_owned());
    for (sql, params) in [
        ("SELECT {{vault:khoa}}", vec![]),
        ("SELECT {{khoa}}", vec![]),
        ("SELECT 'a{{khoa}}'", vec![]),
        ("SELECT ?", vec![Cell::Text("{{vault:khoa}}".into())]),
    ] {
        let trouble = bind(sql, &params, &variable, Dialect::Sqlite).unwrap_err();
        assert!(
            trouble.message.contains("cannot read from the vault"),
            "{sql}: {trouble}"
        );
    }
}

#[test]
fn positions_point_back_into_what_was_typed() {
    let typed = "SELECT {{city}}, tên FROM a";
    let bound = bound(typed, &[]);
    let at = bound.sql.find("tên").unwrap();
    assert_eq!(
        bound.original(at, typed),
        typed[..typed.find("tên").unwrap()].chars().count()
    );
}

#[test]
fn each_dialect_hides_semicolons_in_its_own_quotes_and_comments() {
    for (dialect, sql) in [
        (Dialect::Sqlite, "SELECT ';' AS \";\", [;] -- ;\n /* ; */"),
        (
            Dialect::Postgres,
            "SELECT $tag$ ; $tag$, $$;$$ /* /* ; */ ; */",
        ),
        (Dialect::MySql, "SELECT 'a\\';', `;` # ;"),
        (Dialect::SqlServer, "SELECT [a]];b]"),
    ] {
        let found = scan(sql, dialect)
            .into_iter()
            .filter(|token| token.kind == TokenKind::Semicolon)
            .count();
        assert_eq!(found, 0, "{dialect:?} {sql}");
    }
    // Only PostgreSQL has nested comments.
    let nested = "/* /* */ ; */";
    assert!(
        scan(nested, Dialect::Sqlite)
            .iter()
            .any(|t| t.kind == TokenKind::Semicolon)
    );
}

#[test]
fn only_one_reading_statement_is_allowed() {
    for sql in [
        "SELECT 1",
        "  -- ghi chú\n WITH a AS (SELECT 1) SELECT * FROM a;",
        "VALUES (1)",
        "SELECT ';';",
    ] {
        assert!(only_reads(sql).is_ok(), "{sql}");
    }
    for sql in [
        "DELETE FROM a",
        "attach 'x' as y",
        "PRAGMA user_version",
        "drop table a",
        "EXPLAIN SELECT 1",
    ] {
        assert_eq!(only_reads(sql).unwrap_err().message, READ_ONLY, "{sql}");
    }
    let two = only_reads("SELECT 1; SELECT 2").unwrap_err();
    assert_eq!((two.kind, two.at), (TroubleKind::Refused, Some(10)));
    assert_eq!(only_reads("  ").unwrap_err().kind, TroubleKind::Sql);
}

#[test]
fn renaming_a_table_leaves_columns_of_the_same_name_alone() {
    let sql = "SELECT khach, khach.ten, 'khach' FROM khach JOIN don ON don.khach = khach.id, Khach";
    assert_eq!(
        rename(sql, "khach", "khách mới"),
        "SELECT khach, \"khách mới\".ten, 'khach' FROM \"khách mới\" JOIN don ON don.khach = \"khách mới\".id, \"khách mới\""
    );
    assert_eq!(
        rename("SELECT * FROM \"A b\" WHERE x = 1", "a b", "b"),
        "SELECT * FROM b WHERE x = 1"
    );
}

#[test]
fn formatting_keeps_every_placeholder() {
    let laid_out = format("select a,b from t where id={{userId}} and n='{{ten}}' and c=? and d=$2");
    for kept in ["{{userId}}", "'{{ten}}'", "c = ?", "d = $2"] {
        assert!(laid_out.contains(kept), "{laid_out}");
    }
    assert!(laid_out.lines().count() > 3);
}

#[test]
fn renaming_to_a_word_sql_keeps_for_itself_quotes_it() {
    for name in ["order", "select", "group", "Table", "values"] {
        assert_eq!(
            rename("SELECT a.id FROM a JOIN b ON b.id = a.id", "a", name),
            format!("SELECT \"{name}\".id FROM \"{name}\" JOIN b ON b.id = \"{name}\".id"),
        );
    }
    assert_eq!(
        rename("SELECT * FROM a", "a", "khach_2"),
        "SELECT * FROM khach_2"
    );
}

#[test]
fn renaming_a_table_leaves_an_alias_or_a_with_table_of_that_name_alone() {
    for (sql, renamed) in [
        (
            "SELECT khach.ten FROM don AS khach",
            "SELECT khach.ten FROM don AS khach",
        ),
        (
            "SELECT khach.ten FROM don khach JOIN tinh ON tinh.id = khach.tinh",
            "SELECT khach.ten FROM don khach JOIN tinh ON tinh.id = khach.tinh",
        ),
        (
            "WITH khach AS (SELECT 1 AS id) SELECT khach.id FROM khach",
            "WITH khach AS (SELECT 1 AS id) SELECT khach.id FROM khach",
        ),
        (
            "SELECT khach.ten FROM khach AS khach",
            "SELECT khach.ten FROM kh AS khach",
        ),
        (
            "SELECT * FROM (khach JOIN don ON don.khach = khach.id), (SELECT id, khach FROM don)",
            "SELECT * FROM (kh JOIN don ON don.khach = kh.id), (SELECT id, khach FROM don)",
        ),
        ("SELECT x AS khach FROM khach", "SELECT x AS khach FROM kh"),
    ] {
        assert_eq!(rename(sql, "khach", "kh"), renamed, "{sql}");
    }
}
