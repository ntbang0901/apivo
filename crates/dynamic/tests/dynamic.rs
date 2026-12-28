use std::collections::{BTreeSet, HashSet};
use std::time::{SystemTime, UNIX_EPOCH};

use jiff::{SignedDuration, Timestamp};
use regex::Regex;
use s1post_dynamic::{Dynamic, all, generate};
use serde_json::{Map, Value};

const DRAWS: usize = 300;

fn new(name: &str) -> String {
    generate(name).unwrap_or_else(|| panic!("{name} does not exist"))
}

fn draws(name: &str) -> Vec<String> {
    (0..DRAWS).map(|_| new(name)).collect()
}

/// Variable name => [regular expression, minimum number of distinct values in `DRAWS` draws].
/// These expressions were tried against real values from `postman-collection`. They deliberately reject
/// a few of its bugs: file names with a stray `_` at either end, a User-Agent missing `)`.
fn shapes() -> Map<String, Value> {
    serde_json::from_str(include_str!("shapes.json")).unwrap()
}

#[test]
fn every_value_has_the_shape_postman_gives() {
    let mut wrong = Vec::new();
    for (name, shape) in shapes() {
        let pattern = Regex::new(&format!("^(?:{})$", shape[0].as_str().unwrap())).unwrap();
        let values = draws(&name);
        if let Some(bad) = values.iter().find(|v| !pattern.is_match(v)) {
            wrong.push(format!("{name}: {bad:?} does not match"));
        }
        let distinct = values.iter().collect::<HashSet<_>>().len();
        if distinct < shape[1].as_u64().unwrap() as usize {
            wrong.push(format!("{name}: only {distinct} distinct values"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn list_has_exactly_the_118_postman_names() {
    let listed: Vec<&str> = all().iter().map(|d| d.name).collect();
    let wanted: BTreeSet<String> = shapes().into_iter().map(|(name, _)| name).collect();
    assert_eq!(listed.len(), 118);
    assert_eq!(
        listed
            .iter()
            .map(|n| n.to_string())
            .collect::<BTreeSet<_>>(),
        wanted
    );
}

#[test]
fn every_variable_has_its_own_description() {
    let abouts: HashSet<&str> = all().iter().map(|d| d.about).collect();
    assert_eq!(abouts.len(), 118);
    assert!(
        all()
            .iter()
            .all(|d| !d.about.trim().is_empty() && d.about.chars().count() <= 90)
    );
}

#[test]
fn names_must_match_exactly() {
    for name in [
        "",
        "$",
        "guid",
        "$GUID",
        "$guid ",
        "$randomNothing",
        "{{$guid}}",
    ] {
        assert_eq!(generate(name), None, "{name:?}");
    }
}

#[test]
fn timestamp_is_whole_seconds_now() {
    let now = || {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs()
    };
    let before = now();
    let value: u64 = new("$timestamp").parse().unwrap();
    // Rounding may make it one unit more than the integer part.
    assert!((before..=now() + 1).contains(&value));
}

#[test]
fn iso_timestamp_is_now_in_utc() {
    let text = new("$isoTimestamp");
    assert_eq!((text.len(), text.ends_with('Z')), (24, true), "{text}");
    let value: Timestamp = text.parse().unwrap();
    assert!(Timestamp::now().duration_since(value).abs() < SignedDuration::from_secs(5));
}

#[test]
fn random_int_reaches_both_ends() {
    let seen: HashSet<u32> = (0..30_000)
        .map(|_| new("$randomInt").parse().unwrap())
        .collect();
    assert!(seen.contains(&0) && seen.contains(&1000));
    assert!(seen.iter().all(|n| *n <= 1000));
}

#[test]
fn dates_stay_in_their_window() {
    let age = |name: &str| -> Vec<SignedDuration> {
        draws(name)
            .iter()
            .map(|text| {
                let bare = text.split(" (").next().unwrap();
                let at = Timestamp::strptime("%a %b %d %Y %H:%M:%S GMT%z", bare).unwrap();
                Timestamp::now().duration_since(at)
            })
            .collect()
    };
    let days = |count: i64| SignedDuration::from_hours(24 * count);
    let (zero, day, year) = (SignedDuration::ZERO, days(1), days(366));
    assert!(
        age("$randomDatePast")
            .iter()
            .all(|a| *a > zero && *a < year)
    );
    assert!(age("$randomDatePast").iter().any(|a| *a > days(180)));
    assert!(
        age("$randomDateFuture")
            .iter()
            .all(|a| *a < zero && *a > -year)
    );
    assert!(
        age("$randomDateRecent")
            .iter()
            .all(|a| *a >= zero && *a <= day + SignedDuration::from_secs(5))
    );
}

#[test]
fn coordinates_and_prices_stay_in_range() {
    for (name, low, high) in [
        ("$randomLatitude", -90.0, 90.0),
        ("$randomLongitude", -180.0, 180.0),
        ("$randomPrice", 0.0, 1000.0),
    ] {
        let values: Vec<f64> = draws(name).iter().map(|v| v.parse().unwrap()).collect();
        assert!(values.iter().all(|v| (low..=high).contains(v)), "{name}");
        // It has to spread over nearly the whole range, not merely stay within it.
        let spread = values.iter().copied().fold(f64::MIN, f64::max)
            - values.iter().copied().fold(f64::MAX, f64::min);
        assert!(spread > (high - low) * 0.8, "{name}: {spread}");
    }
}

/// ISO 13616: move the first four characters to the end, turn letters into numbers, mod 97 gives 1.
#[test]
fn iban_check_digits_are_valid() {
    for iban in draws("$randomBankAccountIban") {
        let remainder = iban[4..]
            .chars()
            .chain(iban[..4].chars())
            .fold(0, |sum, c| {
                let digit = c.to_digit(36).unwrap();
                (sum * if digit > 9 { 100 } else { 10 } + digit) % 97
            });
        assert_eq!(remainder, 1, "{iban}");
        assert!((15..=31).contains(&iban.len()));
    }
}

/// Users often put `"name": "{{$randomFullName}}"` in a JSON body.
#[test]
fn values_do_not_break_a_json_string() {
    for Dynamic { name, .. } in all() {
        if matches!(
            *name,
            "$randomLoremParagraphs" | "$randomLoremText" | "$randomLoremLines"
        ) {
            continue;
        }
        for value in draws(name) {
            assert_eq!(
                serde_json::to_string(&value).unwrap(),
                format!("\"{value}\""),
                "{name}"
            );
        }
    }
}

#[test]
fn threads_never_share_a_random_sequence() {
    let guids: Vec<Vec<String>> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..8)
            .map(|_| scope.spawn(|| (0..2_000).map(|_| new("$guid")).collect()))
            .collect();
        workers.into_iter().map(|w| w.join().unwrap()).collect()
    });
    let distinct: HashSet<&String> = guids.iter().flatten().collect();
    assert_eq!(distinct.len(), 16_000);
}

/// Users create accounts with `{{$randomEmail}}` in a loop; a repeat makes the server fail.
/// In 20,000 draws the reference repeats about 20 emails and 70 usernames.
#[test]
fn accounts_rarely_collide() {
    for (name, most) in [("$randomEmail", 120), ("$randomUserName", 300)] {
        let distinct: HashSet<String> = (0..20_000).map(|_| new(name)).collect();
        let repeated = 20_000 - distinct.len();
        assert!(repeated <= most, "{name}: repeated {repeated} times");
    }
}
