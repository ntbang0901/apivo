//! Checks each field of a cron line so the error names the wrong one. The cron library only says
//! something generic.

/// One field: the name users read, the valid range, and words that stand for numbers (from `low`).
struct Field {
    name: &'static str,
    low: u32,
    high: u32,
    words: &'static [&'static str],
}

const MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];
const DAYS: [&str; 7] = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];
const ORDINALS: [&str; 5] = ["first", "second", "third", "fourth", "fifth"];

const FIELDS: [Field; 5] = [
    Field {
        name: "minute",
        low: 0,
        high: 59,
        words: &[],
    },
    Field {
        name: "hour",
        low: 0,
        high: 23,
        words: &[],
    },
    Field {
        name: "day of month",
        low: 1,
        high: 31,
        words: &[],
    },
    Field {
        name: "month",
        low: 1,
        high: 12,
        words: &MONTHS,
    },
    Field {
        name: "day of week",
        low: 0,
        high: 7,
        words: &DAYS,
    },
];
const DAY_OF_MONTH: usize = 2;
const MONTH: usize = 3;
const DAY_OF_WEEK: usize = 4;

/// `parts` has exactly five fields. The error is a sentence for the user.
pub(crate) fn check(parts: &[&str]) -> Result<(), String> {
    for (at, (part, field)) in parts.iter().zip(&FIELDS).enumerate() {
        let wrong = || {
            let names = match field.words {
                [] => String::new(),
                [first, .., last] => format!(", or {first} to {last}"),
                [only] => format!(", or {only}"),
            };
            format!(
                "the {} field ({}) takes {} to {}{names}, not \"{part}\"",
                ORDINALS[at], field.name, field.low, field.high
            )
        };
        if !part.split(',').all(|item| is_item(at, field, item)) {
            return Err(wrong());
        }
    }
    Ok(())
}

/// The smallest day in the day field is past the end of every chosen month, like February 31. Scanning
/// until that is proven takes a full second. With a day of week the schedule still fires, because cron
/// treats the two fields as "or". `parts` has passed [`check`].
pub(crate) fn never_comes(parts: &[&str]) -> bool {
    if !["*", "?"].contains(&parts[DAY_OF_WEEK]) {
        return false;
    }
    let first_day = parts[DAY_OF_MONTH].split(',').map(|item| {
        let start = item.split(['/', '-']).next().unwrap_or_default();
        let start = start.trim_end_matches(['w', 'W']);
        start.parse::<u32>().unwrap_or(1)
    });
    let first_day = first_day.min().unwrap_or(1);
    let number = |text: &str| match MONTHS
        .iter()
        .position(|name| name.eq_ignore_ascii_case(text))
    {
        Some(at) => at + 1,
        None => text.parse().unwrap_or(1),
    };
    let has_month = |month: usize| {
        parts[MONTH].split(',').any(|item| {
            let (range, step) = item.split_once('/').unwrap_or((item, "1"));
            let (from, to) = match range.split_once('-') {
                Some((from, to)) => (number(from), number(to)),
                None if range == "*" || item.contains('/') => (number(range), 12),
                None => (number(range), number(range)),
            };
            let step = step.parse::<usize>().unwrap_or(1).max(1);
            (from..=to).contains(&month) && (month - from).is_multiple_of(step)
        })
    };
    !(1..=12).any(|month| {
        let days = match month {
            2 => 29,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        };
        has_month(month) && first_day <= days
    })
}

fn is_item(at: usize, field: &Field, item: &str) -> bool {
    let (range, step) = match item.split_once('/') {
        Some((range, step)) => (range, Some(step)),
        None => (item, None),
    };
    if step.is_some_and(|step| step.parse::<u32>().map_or(true, |step| step == 0)) {
        return false;
    }
    let value = |text: &str| {
        let word = field
            .words
            .iter()
            .position(|word| word.eq_ignore_ascii_case(text));
        let value = match word {
            Some(index) => field.low.max(u32::from(at != DAY_OF_WEEK)) + index as u32,
            None => text.parse().ok()?,
        };
        (field.low..=field.high).contains(&value).then_some(value)
    };
    let upper = range.to_ascii_uppercase();
    if range == "*" || (range == "?" && (at == DAY_OF_MONTH || at == DAY_OF_WEEK)) {
        return true;
    }
    if at == DAY_OF_MONTH {
        // Last day of the month, and the weekday nearest day N.
        if upper == "L" || upper == "LW" {
            return true;
        }
        if let Some(day) = upper.strip_suffix('W') {
            return value(day).is_some();
        }
    }
    if at == DAY_OF_WEEK {
        if let Some(day) = upper.strip_suffix('L') {
            return value(day).is_some();
        }
        if let Some((day, nth)) = range.split_once('#') {
            let is_nth = nth.parse::<u32>().is_ok_and(|nth| (1..=5).contains(&nth));
            return value(day).is_some() && is_nth;
        }
    }
    match range.split_once('-') {
        Some((from, to)) => value(from)
            .zip(value(to))
            .is_some_and(|(from, to)| from <= to),
        None => value(range).is_some(),
    }
}
