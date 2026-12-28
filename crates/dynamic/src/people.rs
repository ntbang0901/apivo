//! People, companies, addresses.

use crate::dice::Dice;
use crate::words;

pub fn full_name(dice: &mut Dice) -> String {
    let name = format!(
        "{} {}",
        dice.choose(words::FIRST_NAMES),
        dice.choose(words::LAST_NAMES)
    );
    match dice.int(0, 7) {
        0 => format!("{} {name}", dice.choose(words::NAME_PREFIXES)),
        1 => format!("{name} {}", dice.choose(words::NAME_SUFFIXES)),
        _ => name,
    }
}

pub fn job_title(dice: &mut Dice) -> String {
    three(
        dice,
        [words::JOB_DESCRIPTORS, words::JOB_AREAS, words::JOB_TYPES],
    )
}

pub fn product_name(dice: &mut Dice) -> String {
    three(
        dice,
        [
            words::PRODUCT_ADJECTIVES,
            words::PRODUCT_MATERIALS,
            words::PRODUCTS,
        ],
    )
}

pub fn catch_phrase(dice: &mut Dice) -> String {
    three(
        dice,
        [
            words::CATCH_ADJECTIVES,
            words::CATCH_DESCRIPTORS,
            words::CATCH_NOUNS,
        ],
    )
}

pub fn business_speak(dice: &mut Dice) -> String {
    three(
        dice,
        [words::BS_VERBS, words::BS_ADJECTIVES, words::BS_NOUNS],
    )
}

fn three(dice: &mut Dice, lists: [&'static str; 3]) -> String {
    lists.map(|list| dice.choose(list)).join(" ")
}

pub fn company_name(dice: &mut Dice) -> String {
    let [a, b, c] = [(); 3].map(|()| dice.choose(words::LAST_NAMES));
    match dice.int(0, 2) {
        0 => format!("{a} {}", dice.choose(words::COMPANY_SUFFIXES)),
        1 => format!("{a} - {b}"),
        _ => format!("{a}, {b} and {c}"),
    }
}

pub fn city(dice: &mut Dice) -> String {
    let invented = |dice: &mut Dice| {
        let name = dice.choose(words::FIRST_NAMES);
        format!("{name}{}", dice.choose(words::CITY_ENDINGS))
    };
    match dice.int(0, 2) {
        0 => dice.pick(words::CITIES),
        1 => invented(dice),
        _ => format!("{} {}", dice.choose(words::CITY_PREFIXES), invented(dice)),
    }
}

pub fn street_name(dice: &mut Dice) -> String {
    let list = if dice.coin() {
        words::FIRST_NAMES
    } else {
        words::LAST_NAMES
    };
    format!(
        "{} {}",
        dice.choose(list),
        dice.choose(words::STREET_SUFFIXES)
    )
}

pub fn street_address(dice: &mut Dice) -> String {
    let digits = dice.int(3, 5);
    format!("{} {}", dice.chars("0123456789", digits), street_name(dice))
}

/// Degrees with four decimals, from `-limit` to `limit`.
pub fn coordinate(dice: &mut Dice, limit: u64) -> String {
    let steps = dice.int(0, 2 * limit * 10_000);
    format!("{:.4}", steps as f64 / 10_000.0 - limit as f64)
}
