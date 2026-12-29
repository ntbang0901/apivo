//! A truncated or scrambled file may only produce an error, never crash the app.

use std::{
    io,
    time::{Duration, Instant},
};

use s1post_exchange::{Alone, Beside, Chosen, Source};
use serde_json::{Map, json};

const SAMPLES: &[(&str, &str)] = &[
    ("a.yaml", include_str!("../tests/fixtures/shop.yaml")),
    (
        "a.json",
        include_str!("../tests/fixtures/petstore-swagger.json"),
    ),
    ("a.raml", include_str!("../tests/fixtures/raml/api.raml")),
    (
        "a.wsdl",
        include_str!("../tests/fixtures/wsdl/warehouse.wsdl"),
    ),
    ("a.wadl", include_str!("../tests/fixtures/wadl/books.wadl")),
];

/// Pseudo-random numbers with a fixed seed, so every failure can be reproduced.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % sides as u64) as usize
    }
}

fn read(name: &str, bytes: &[u8]) {
    read_beside(name, bytes, &Alone);
}

fn read_beside(name: &str, bytes: &[u8], beside: &dyn Beside) {
    let source = Source { name, bytes };
    let options = [json!({}), json!({ "samples": "types", "folders": "paths" })];
    for format in crate::formats()
        .iter()
        .filter(|one| one.recognizes(&source))
    {
        for options in &options {
            let options: &Map<_, _> = options.as_object().unwrap();
            let chosen = Chosen::new(format.options(), options);
            let _ = format.read(&source, &chosen, beside);
        }
    }
}

#[test]
fn a_cut_off_file_never_stops_the_app() {
    for (name, text) in SAMPLES {
        let step = text.len() / 150 + 1;
        for end in (0..text.len()).step_by(step) {
            read(name, &text.as_bytes()[..end]);
        }
    }
}

#[test]
fn a_shuffled_file_never_stops_the_app() {
    let mut dice = Dice(0x5150_0057);
    for (name, text) in SAMPLES {
        for _ in 0..200 {
            let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
            for _ in 0..=dice.roll(4) {
                let at = dice.roll(lines.len());
                let other = dice.roll(lines.len());
                match dice.roll(5) {
                    0 => lines.swap(at, other),
                    1 => drop(lines.remove(at)),
                    2 => lines[at] = lines[other].clone(),
                    3 => {
                        let line: Vec<char> = lines[at].chars().collect();
                        let cut = dice.roll(line.len() + 1);
                        lines[at] = line[cut..].iter().collect();
                    }
                    _ => {
                        let mut bytes = std::mem::take(&mut lines[at]).into_bytes();
                        if !bytes.is_empty() {
                            let at = dice.roll(bytes.len());
                            bytes[at] = dice.roll(256) as u8;
                        }
                        lines[at] = String::from_utf8_lossy(&bytes).into_owned();
                    }
                }
            }
            read(name, lines.join("\n").as_bytes());
        }
    }
}

/// Everything the readers do with `text` ends soon. A stack overflow here takes the whole test run with it,
/// like it would the app.
fn ends_soon(name: &str, text: &str, beside: &dyn Beside) {
    let source = Source {
        name,
        bytes: text.as_bytes(),
    };
    assert!(
        crate::formats().iter().any(|one| one.recognizes(&source)),
        "no reader took {name}"
    );
    let start = Instant::now();
    read_beside(name, text.as_bytes(), beside);
    let took = start.elapsed();
    assert!(took < Duration::from_secs(20), "took {took:?}");
}

#[test]
fn aliases_inside_aliases_do_not_nest_without_end() {
    let (open, close) = ("[".repeat(150), "]".repeat(150));
    let mut text = format!("openapi: 3.0.0\ninfo: {{}}\npaths: {{}}\nx-0: &a0 {open}1{close}\n");
    for at in 1..75 {
        text += &format!("x-{at}: &a{at} {open}*a{} {close}\n", at - 1);
    }
    ends_soon("a.yaml", &text, &Alone);
}

#[test]
fn a_pattern_repeating_repeats_ends() {
    let pattern = "^(([a-z]{9000}){9000}){9000}$";
    let schema = json!({ "type": "object", "required": ["a"],
        "properties": { "a": { "type": "string", "pattern": pattern } } });
    let spec = json!({ "openapi": "3.0.0", "info": {}, "paths": { "/a": { "post": {
        "requestBody": { "content": { "application/json": { "schema": schema } } } } } } });
    ends_soon("a.json", &spec.to_string(), &Alone);
}

/// A service whose only message holds the type `t:T` that `types` declares.
fn wsdl(types: &str) -> String {
    include_str!("../tests/fixtures/wsdl/hostile.wsdl").replace("<!--types-->", types)
}

#[test]
fn schema_parts_leading_back_to_themselves_end() {
    let (open, close) = ("<xs:sequence>".repeat(150), "</xs:sequence>".repeat(150));
    let twice = |part: &str| part.repeat(2);
    let types = [
        // Many blocks deep before the group is met again.
        format!(
            r#"<xs:group name="g">{open}<xs:group ref="t:g"/>{close}</xs:group>
            <xs:complexType name="T"><xs:group ref="t:g"/></xs:complexType>"#
        ),
        // Doubling at every level.
        format!(
            r#"<xs:attributeGroup name="g">{}</xs:attributeGroup>
            <xs:complexType name="T"><xs:attributeGroup ref="t:g"/></xs:complexType>"#,
            twice(r#"<xs:attributeGroup ref="t:g"/>"#)
        ),
        format!(
            r#"<xs:complexType name="T"><xs:complexContent>{}</xs:complexContent></xs:complexType>"#,
            twice(r#"<xs:extension base="t:T"/>"#)
        ),
        r#"<xs:simpleType name="T"><xs:union memberTypes="t:T"/></xs:simpleType>"#.to_owned(),
        r#"<xs:simpleType name="T"><xs:list itemType="t:T"/></xs:simpleType>"#.to_owned(),
    ];
    for one in types {
        ends_soon("a.wsdl", &wsdl(&one), &Alone);
    }
}

#[test]
fn a_large_file_included_many_times_is_not_copied_every_time() {
    struct Large(Vec<u8>);

    impl Beside for Large {
        fn read(&self, _: &str) -> io::Result<Vec<u8>> {
            Ok(self.0.clone())
        }
    }

    let large = Large(format!("[{}]\n", "1,".repeat(50_000)).into_bytes());
    let text = format!(
        "#%RAML 1.0\ntitle: a\ntypes:\n  T:\n    type: array\n    default: [{}]\n/a:\n  get:\n",
        "!include b.yaml, ".repeat(100)
    );
    let mut files = crate::files::Files::alone(text.as_bytes(), &large).unwrap();
    let issues = crate::raml::convert(&mut files, &large).unwrap();
    let told = issues.iter().filter(|one| one.text.contains("too much"));
    assert_eq!(told.count(), 1);
    let (size, _) = files.root().extent();
    assert!(size < 2_500_000, "{size}");
}
