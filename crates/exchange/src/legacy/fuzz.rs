//! Truncated or scrambled projects and test plans may only produce errors, never crash the app.

use serde_json::Map;

use crate::{Alone, Chosen, Source, formats};

const SAMPLES: [&str; 2] = [
    include_str!("../../tests/fixtures/soapui/shop-soapui-project.xml"),
    include_str!("../../tests/fixtures/jmeter/shop.jmx"),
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

fn read(bytes: &[u8]) {
    let source = Source {
        name: "a.xml",
        bytes,
    };
    for format in formats().iter().filter(|one| one.recognizes(&source)) {
        let options = Map::new();
        let chosen = Chosen::new(format.options(), &options);
        let _ = format.read(&source, &chosen, &Alone);
    }
}

#[test]
fn a_cut_off_file_never_stops_the_app() {
    for text in SAMPLES {
        let step = text.len() / 200 + 1;
        for end in (0..text.len()).step_by(step) {
            read(&text.as_bytes()[..end]);
        }
    }
}

#[test]
fn a_shuffled_file_never_stops_the_app() {
    let mut dice = Dice(0x5150_0057);
    for text in SAMPLES {
        for _ in 0..300 {
            let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
            for _ in 0..=dice.roll(4) {
                let at = dice.roll(lines.len());
                let other = dice.roll(lines.len());
                match dice.roll(4) {
                    0 => lines.swap(at, other),
                    1 => drop(lines.remove(at)),
                    2 => lines[at] = lines[other].clone(),
                    // Replace a character with one that tends to break syntax.
                    _ => {
                        let mut line: Vec<char> = lines[at].chars().collect();
                        if !line.is_empty() {
                            let place = dice.roll(line.len());
                            let odd = ['<', '>', '"', '&', '$', '{', '}', '(', 'é'];
                            line[place] = odd[dice.roll(odd.len())];
                        }
                        lines[at] = line.into_iter().collect();
                    }
                }
            }
            read(lines.join("\n").as_bytes());
        }
    }
}
