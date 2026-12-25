use s1post_inspect::shape::{Shape, of_json, of_xml};

fn shape<const N: usize>(rows: [(&str, &[&str]); N]) -> Shape {
    let row = |(path, names): (&str, &[&str])| {
        let names = names.iter().map(|name| (*name).to_owned()).collect();
        (path.to_owned(), names)
    };
    rows.into_iter().map(row).collect()
}

#[test]
fn keys_of_every_level_are_known() {
    let text = r#"{"items": [{"id": 1}, {"id": 2, "a/b~": {"x": 1}}], "tổng": 2}"#;
    assert_eq!(
        of_json(text),
        shape([
            ("", &["items", "tổng"]),
            ("/items/*", &["id", "a/b~"]),
            ("/items/*/a~1b~0", &["x"]),
        ])
    );
    assert_eq!(of_json("[[{\"a\": 1}]]"), shape([("/*/*", &["a"])]));
    assert_eq!(of_json("hỏng"), Shape::new());
}

#[test]
fn tags_and_attributes_of_xml_are_known() {
    let text = "<?xml version='1.0'?><shop><book id='1' lang='vi'><title/></book><book new=''/>";
    assert_eq!(
        of_xml(text),
        shape([
            ("", &["shop"]),
            ("/shop", &["book"]),
            ("/shop/book", &["@id", "@lang", "title", "@new"]),
        ])
    );
}

#[test]
fn huge_objects_are_cut_short() {
    let keys: Vec<String> = (0..20_000)
        .map(|index| format!("\"k{index}\": 1"))
        .collect();
    let text = format!("{{{}}}", keys.join(","));
    assert_eq!(of_json(&text)[""].len(), 5000);
}
