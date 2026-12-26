//! Kiểm từng ô của một dòng cron, để câu lỗi chỉ đúng ô sai. Thư viện cron chỉ nói chung chung.

/// Một ô: tên người dùng đọc, khoảng số hợp lệ, và tên chữ thay được cho số (tính từ `low`).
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
const ORDINALS: [&str; 5] = ["đầu", "hai", "ba", "tư", "năm"];

const FIELDS: [Field; 5] = [
    Field {
        name: "phút",
        low: 0,
        high: 59,
        words: &[],
    },
    Field {
        name: "giờ",
        low: 0,
        high: 23,
        words: &[],
    },
    Field {
        name: "ngày trong tháng",
        low: 1,
        high: 31,
        words: &[],
    },
    Field {
        name: "tháng",
        low: 1,
        high: 12,
        words: &MONTHS,
    },
    Field {
        name: "thứ trong tuần",
        low: 0,
        high: 7,
        words: &DAYS,
    },
];
const DAY_OF_MONTH: usize = 2;
const DAY_OF_WEEK: usize = 4;

/// `parts` là đúng năm ô. Lỗi là câu cho người dùng đọc.
pub(crate) fn check(parts: &[&str]) -> Result<(), String> {
    for (at, (part, field)) in parts.iter().zip(&FIELDS).enumerate() {
        let wrong = || {
            let names = match field.words {
                [] => String::new(),
                [first, .., last] => format!(", hoặc {first} tới {last}"),
                [only] => format!(", hoặc {only}"),
            };
            format!(
                "ô thứ {} là {}, chỉ từ {} tới {}{names}. Đang ghi \"{part}\"",
                ORDINALS[at], field.name, field.low, field.high
            )
        };
        if !part.split(',').all(|item| is_item(at, field, item)) {
            return Err(wrong());
        }
    }
    Ok(())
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
        // Ngày cuối tháng, và ngày làm việc gần ngày N nhất.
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
