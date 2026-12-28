use crate::dice::Dice;
use crate::{text, words};

pub fn name(dice: &mut Dice, extensions: &'static str) -> String {
    let count = dice.int(1, 3);
    let parts: Vec<String> = (0..count).map(|_| slug(&text::word(dice))).collect();
    format!("{}.{}", parts.join("_"), dice.choose(extensions))
}

pub fn path(dice: &mut Dice) -> String {
    let directory = dice.choose(words::DIRECTORIES);
    format!("{directory}/{}", name(dice, words::EXTENSIONS))
}

/// Keeps only letters and digits; every run of other characters becomes one `_`.
fn slug(word: &str) -> String {
    word.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("_")
        .to_ascii_lowercase()
}
