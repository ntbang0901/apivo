use s1post_inspect::table::{CellKind, Table};

fn texts(table: &Table, column: usize, rows: &[u32]) -> Vec<String> {
    let cell = |row: &u32| table.cell(*row as usize, column).1.into_owned();
    rows.iter().map(cell).collect()
}

const BOOKS: &str = r#"{"page": 1, "items": [
  {"id": 10, "title": "Số \"đỏ\"", "author": {"name": "Vũ"}},
  {"id": 9007199254740993, "title": "tắt đèn"},
  {"title": null, "id": 9, "Ä": [1, 2]}
]}"#;

#[test]
fn columns_come_from_every_row() {
    let table = Table::from_json(BOOKS.into()).unwrap();
    assert_eq!(table.columns, ["id", "title", "author", "Ä"]);
    assert_eq!(table.len(), 3);
    assert_eq!(table.cell(0, 1), (CellKind::Text, "Số \"đỏ\"".into()));
    assert_eq!(
        table.cell(0, 2),
        (CellKind::Nested, "{\"name\": \"Vũ\"}".into())
    );
    assert_eq!(
        table.cell(1, 0),
        (CellKind::Word, "9007199254740993".into())
    );
    assert_eq!(table.cell(1, 2).0, CellKind::Missing);
}

#[test]
fn only_lists_of_objects_are_tables() {
    for text in [
        "[]",
        "[1, 2]",
        "[{\"a\": 1}, 2]",
        "{\"a\": 1}",
        "{\"a\": [{\"x\": 1}], \"b\": [{\"x\": 1}]}",
        "[{}]",
        "hỏng",
    ] {
        assert!(Table::from_json(text.into()).is_none(), "{text}");
    }
    assert!(Table::from_json("[{\"a\": 1}]".into()).is_some());
}

#[test]
fn numbers_are_sorted_as_numbers_and_empty_cells_stay_last() {
    let table = Table::from_json(BOOKS.into()).unwrap();
    let ids = |descending| texts(&table, 0, &table.order(Some((0, descending)), ""));
    assert_eq!(ids(false), ["9", "10", "9007199254740993"]);
    assert_eq!(ids(true), ["9007199254740993", "10", "9"]);
    assert_eq!(table.order(Some((1, false)), ""), [0, 1, 2]);
    assert_eq!(table.order(Some((1, true)), ""), [1, 0, 2]);
}

#[test]
fn the_filter_looks_in_every_cell_and_ignores_case() {
    let table = Table::from_json(BOOKS.into()).unwrap();
    assert_eq!(table.order(None, " VŨ "), [0]);
    assert_eq!(table.order(None, "Tắt"), [1]);
    assert_eq!(table.order(None, "không có"), [] as [u32; 0]);
}

#[test]
fn csv_keeps_quotes_line_breaks_and_uneven_rows() {
    let text = "id,tên\r\n1,\"Dế, \"\"Mèn\"\"\n🦗\"\r\n\r\n2,Số đỏ,dư\r\n3\r\n";
    let table = Table::from_csv(text.into()).unwrap();
    assert_eq!(table.columns, ["id", "tên", ""]);
    assert_eq!(table.len(), 3);
    assert_eq!(table.cell(0, 1).1, "Dế, \"Mèn\"\n🦗");
    assert_eq!(table.cell(1, 2).1, "dư");
    assert_eq!(table.cell(2, 1).0, CellKind::Missing);
    assert_eq!(table.order(Some((0, true)), ""), [2, 1, 0]);
}

#[test]
fn the_separator_is_guessed() {
    for (text, columns) in [
        ("a;b;c\n1,5;2;3", 3),
        ("a\tb\n1, 2\t3", 2),
        ("a|b\n1|2", 2),
        ("chỉ một cột\n1", 1),
        ("a,b\n\"x;y\",2", 2),
    ] {
        let table = Table::from_csv(text.into()).unwrap();
        assert_eq!(table.columns.len(), columns, "{text}");
    }
    assert!(Table::from_csv("".into()).is_none());
    let table = Table::from_csv("a,b".into()).unwrap();
    assert!(table.is_empty());
    assert_eq!(table.order(Some((0, false)), "x"), [] as [u32; 0]);
}
