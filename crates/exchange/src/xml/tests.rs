use super::*;

fn read(text: &str) -> Document {
    parse(text.as_bytes()).unwrap()
}

fn error(text: &str) -> (String, Option<(usize, usize)>) {
    let error = parse(text.as_bytes()).err().unwrap();
    (error.message, error.at)
}

#[test]
fn names_carry_their_namespaces() {
    let document = read(
        "<a:x xmlns:a='urn:a' xmlns='urn:d' a:k='1' plain='2'>\
         <y type='a:T' xmlns:a='urn:b'/><a:z/></a:x>",
    );
    let root = &document.root;
    assert_eq!((&*root.namespace, root.name.as_str()), ("urn:a", "x"));
    assert_eq!(root.attribute_in("urn:a", "k"), Some("1"));
    assert_eq!(root.value("plain"), "2");
    let y = root.child("y").unwrap();
    assert_eq!(&*y.namespace, "urn:d");
    assert_eq!(y.resolve(y.value("type")), ("urn:b".into(), "T".into()));
    assert_eq!(y.resolve("T"), ("urn:d".into(), "T".into()));
    assert_eq!(&*root.child("z").unwrap().namespace, "urn:a");
    assert_eq!(root.prefix_of("urn:a"), Some("a"));
}

#[test]
fn text_keeps_entities_and_cdata_together() {
    let document = read("<x> a &lt;&amp;&#65;&#x1F600; <![CDATA[<b>]]> <y>Việt</y></x>");
    assert_eq!(document.root.text(), " a <&A😀 <b> Việt");
}

#[test]
fn the_declared_encoding_is_followed() {
    let mut bytes = b"<?xml version='1.0' encoding='ISO-8859-1'?><x>caf\xe9</x>".to_vec();
    assert_eq!(parse(&bytes).unwrap().root.text(), "café");
    bytes = "<x>é</x>"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    bytes.splice(0..0, [0xff, 0xfe]);
    assert_eq!(parse(&bytes).unwrap().root.text(), "é");
}

#[test]
fn a_cut_off_file_points_at_the_open_tag() {
    let (message, at) = error("<a>\n  <b>\n    <c/>");
    assert!(
        message.contains("<b>") && message.contains("cắt cụt"),
        "{message}"
    );
    assert_eq!(at, Some((2, 3)));
    let (message, at) = error("<a>\n  <b></a>");
    assert_eq!(message, "cần đóng thẻ b trước, nhưng gặp </a>");
    assert_eq!(at.unwrap().0, 2);
    assert_eq!(error("").1, Some((1, 1)));
    assert_eq!(error("<a b=></a>").1.map(|at| at.0), Some(1));
}

#[test]
fn files_cannot_define_entities_or_reach_outside() {
    let attack = "<!DOCTYPE a [<!ENTITY x SYSTEM 'file:///etc/passwd'>]><a>&x;</a>";
    assert!(error(attack).0.contains("thực thể"));
    assert!(error("<a>&x;</a>").0.contains("&x;"));
    assert!(error("<a v='&x;'/>").0.contains("thực thể"));
    let external = "<!DOCTYPE a SYSTEM 'http://example.invalid/a.dtd'><a>ok</a>";
    assert_eq!(read(external).root.text(), "ok");
}

#[test]
fn a_very_deep_file_is_refused() {
    let text = "<a>".repeat(100_000);
    assert!(error(&text).0.contains("sâu"));
}

#[test]
fn only_the_root_is_read_to_tell_the_format() {
    let found = root(b"<?xml version='1.0'?>\n<!-- x --><w:definitions xmlns:w='urn:w'><broken");
    assert_eq!(found, Some(("urn:w".into(), "definitions".into())));
    assert_eq!(root(b"{\"a\": 1}"), None);
    assert_eq!(root(b"curl https://a.vn <x>"), None);
}
