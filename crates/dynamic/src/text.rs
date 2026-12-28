use crate::dice::Dice;
use crate::words;

/// One word without spaces.
pub fn word(dice: &mut Dice) -> String {
    let list = words::EVERYDAY[dice.int(0, words::EVERYDAY.len() as u64 - 1) as usize];
    let entry: Vec<&str> = dice.choose(list).split(' ').collect();
    entry[dice.int(0, entry.len() as u64 - 1) as usize].to_owned()
}

pub fn words(dice: &mut Dice) -> String {
    let count = dice.int(2, 5);
    join(count, " ", || word(dice))
}

pub fn phrase(dice: &mut Dice) -> String {
    let mut out = String::new();
    for piece in dice.choose(words::PHRASES).split('{') {
        let Some((slot, rest)) = piece.split_once('}') else {
            out.push_str(piece);
            continue;
        };
        out.push_str(dice.choose(match slot {
            "abbreviation" => words::ABBREVIATIONS,
            "adjective" => words::ADJECTIVES,
            "ing" => words::ING_VERBS,
            "noun" => words::NOUNS,
            _ => words::VERBS,
        }));
        out.push_str(rest);
    }
    out
}

pub fn lorem(dice: &mut Dice, separator: &str) -> String {
    join(3, separator, || dice.pick(words::LOREM))
}

pub fn sentence(dice: &mut Dice) -> String {
    let count = dice.int(3, 10);
    let text = join(count, " ", || dice.pick(words::LOREM));
    capitalize(&text) + "."
}

pub fn sentences(dice: &mut Dice, low: u64, high: u64, separator: &str) -> String {
    let count = dice.int(low, high);
    join(count, separator, || sentence(dice))
}

/// Paragraphs are separated by `\n \r`, which looks like a typo but is kept for compatibility.
pub fn paragraphs(dice: &mut Dice) -> String {
    join(3, "\n \r", || sentences(dice, 3, 6, " "))
}

pub fn any_lorem(dice: &mut Dice) -> String {
    match dice.int(0, 5) {
        0 => lorem(dice, " "),
        1 => sentence(dice),
        2 => sentences(dice, 2, 6, " "),
        3 => sentences(dice, 1, 5, "\n"),
        4 => sentences(dice, 3, 6, " "),
        _ => paragraphs(dice),
    }
}

fn join(count: u64, separator: &str, mut make: impl FnMut() -> String) -> String {
    let parts: Vec<String> = (0..count).map(|_| make()).collect();
    parts.join(separator)
}

pub fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}
