//! Read the text of a file into a tree with positions.

mod json;
mod node;
mod yaml;

pub use node::{At, Node, Value, json_number};

/// The spot that makes the whole file unreadable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Broken {
    pub reason: String,
    /// In bytes from the start of the file.
    pub offset: usize,
}

pub fn parse(text: &str, file: u16) -> Result<Node, Broken> {
    if !text.trim_start().starts_with(['{', '[']) {
        return yaml::parse(text, file);
    }
    json::parse(text, file).or_else(|broken| {
        // YAML may also start with a bracket. If both fail, the JSON message is clearer.
        yaml::parse(text, file).map_err(|_| broken)
    })
}

/// Line and column counted from 1.
pub fn line_and_column(text: &str, offset: usize) -> (usize, usize) {
    let mut end = offset.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let before = &text[..end];
    let start = before.rfind('\n').map_or(0, |at| at + 1);
    (
        before.bytes().filter(|byte| *byte == b'\n').count() + 1,
        before[start..].chars().count() + 1,
    )
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn read(text: &str) -> serde_json::Value {
        parse(text, 0).unwrap().to_json()
    }

    fn fails(text: &str) -> (String, (usize, usize)) {
        let broken = parse(text, 0).unwrap_err();
        (broken.reason, line_and_column(text, broken.offset))
    }

    #[test]
    fn json_and_yaml_give_the_same_tree() {
        let value = json!({
            "tên": "Cửa hàng 😀", "n": 9_007_199_254_740_993_i64, "t": true, "không": null,
            "danh sách": [1, "2", { "a": [] }], "x": "a\n\"b\"",
        });
        assert_eq!(read(&value.to_string()), value);
        let yaml = "tên: Cửa hàng 😀\nn: 9007199254740993\nt: true\nkhông:\ndanh sách: [1, '2', {a: []}]\nx: \"a\\n\\\"b\\\"\"\n";
        assert_eq!(read(yaml), value);
    }

    #[test]
    fn numbers_keep_the_way_they_were_written() {
        let node = parse("version: 1.10\nzip: 007\nday: 2026-01-02\n", 0).unwrap();
        assert_eq!(node.string("version"), "1.10");
        assert_eq!(node.get("zip").unwrap().text(), Some("007"));
        assert_eq!(node.get("day").unwrap().text(), Some("2026-01-02"));
    }

    #[test]
    fn every_value_knows_its_line() {
        let text = "a: 1\nb:\n  - x\n  - tên: ở đây\n";
        let node = parse(text, 0).unwrap();
        let deep = node.get("b").unwrap().list()[1].get("tên").unwrap();
        assert_eq!(line_and_column(text, deep.at.offset as usize), (4, 10));
        let text = "{\n  \"a\": [1,\n    2]\n}";
        let node = parse(text, 0).unwrap();
        let second = &node.get("a").unwrap().list()[1];
        assert_eq!(line_and_column(text, second.at.offset as usize), (3, 5));
    }

    #[test]
    fn anchors_and_merged_maps_are_filled_in() {
        let text = "chung: &c {a: 1, b: 2}\nriêng:\n  <<: *c\n  b: 3\nlại: *c\n";
        assert_eq!(
            read(text),
            json!({ "chung": { "a": 1, "b": 2 }, "riêng": { "a": 1, "b": 3 }, "lại": { "a": 1, "b": 2 } })
        );
        let node = parse(text, 0).unwrap();
        let own = node.get("riêng").unwrap().entries();
        let keys: Vec<&str> = own.iter().map(|(key, _)| &**key).collect();
        assert_eq!(keys, ["a", "b"]);
    }

    #[test]
    fn control_characters_do_not_stop_the_file() {
        assert_eq!(
            read("a: \"x\u{1}\u{9f}y\"\nb: 1"),
            json!({ "a": "x \u{a0}y", "b": 1 })
        );
    }

    #[test]
    fn small_mistakes_are_forgiven() {
        assert_eq!(read("{\"a\": [1, 2,], }"), json!({ "a": [1, 2] }));
        assert_eq!(read("{a: 1}"), json!({ "a": 1 }));
        assert_eq!(read(""), json!(null));
    }

    #[test]
    fn broken_files_say_where_and_why() {
        let (reason, at) = fails("{\n  \"a\": 1\n  \"b\": 2\n}");
        assert_eq!(at, (3, 3));
        assert!(reason.contains("comma"), "{reason}");
        let (reason, at) = fails("{\n  \"a\": {");
        assert_eq!(at, (2, 9));
        assert!(reason.contains("truncated"), "{reason}");
        let (reason, at) = fails("a: 1\nb: 'chưa đóng\n");
        assert_eq!(at.0, 2);
        assert!(reason.contains("closing quote"), "{reason}");
        let (reason, at) = fails("a:\n  b: 1\n c: 2\n");
        assert_eq!(at.0, 3);
        assert!(reason.contains("indent"), "{reason}");
    }

    #[test]
    fn a_file_cannot_grow_without_end() {
        let mut text = "a0: &a0 [x, x, x, x, x, x, x, x, x, x]\n".to_owned();
        for level in 1..12 {
            let copies = vec![format!("*a{}", level - 1); 10].join(", ");
            text += &format!("a{level}: &a{level} [{copies}]\n");
        }
        assert!(fails(&text).0.contains("too large"));
        assert!(fails(&"[".repeat(100_000)).0.contains("too deep"));
        assert!(parse(&"- ".repeat(100_000), 0).is_err());
    }
}
