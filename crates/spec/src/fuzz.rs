//! A truncated or scrambled file may only produce an error, never crash the app.

use s1post_exchange::{Alone, Chosen, Source};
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
    let source = Source { name, bytes };
    let options = [json!({}), json!({ "samples": "types", "folders": "paths" })];
    for format in crate::formats()
        .iter()
        .filter(|one| one.recognizes(&source))
    {
        for options in &options {
            let options: &Map<_, _> = options.as_object().unwrap();
            let chosen = Chosen::new(format.options(), options);
            let _ = format.read(&source, &chosen, &Alone);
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
