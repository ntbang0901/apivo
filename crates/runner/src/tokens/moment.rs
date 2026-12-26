//! Thời điểm tính bằng mili giây từ 1970.

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

pub(crate) fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| {
        i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
    })
}

/// Hạn dùng server ghi trong response. Mỗi server ghi một kiểu: còn bao nhiêu giây, thời điểm tính bằng
/// giây hay mili giây, hoặc ngày giờ dạng ISO.
pub(super) fn deadline(value: &Value, now: i64) -> Option<i64> {
    let number = match value {
        Value::Number(number) => number.as_f64()?,
        Value::String(text) => match text.trim().parse() {
            Ok(number) => number,
            Err(_) => return iso(text.trim()),
        },
        _ => return None,
    };
    if !number.is_finite() || number < 0.0 {
        return None;
    }
    let number = number as i64;
    Some(match number {
        // Không token nào sống tới 30 năm, còn thời điểm hiện nay thì đã quá mốc này từ năm 2001.
        ..1_000_000_000 => now.saturating_add(number * 1000),
        1_000_000_000..100_000_000_000 => number * 1000,
        _ => number,
    })
}

/// `2026-12-26T08:09:10.123+07:00`. Thiếu múi giờ thì coi là UTC.
fn iso(text: &str) -> Option<i64> {
    let (date, time) = text.split_once(['T', 't', ' '])?;
    let mut date = date.splitn(3, '-').map(|part| part.parse::<i64>().ok());
    let (year, month, day) = (date.next()??, date.next()??, date.next()??);
    if !(1970..=9999).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let zone_at = time.find(['Z', 'z', '+', '-']).unwrap_or(time.len());
    let (clock, zone) = time.split_at(zone_at);
    let mut clock = clock.splitn(3, ':');
    let (hour, minute) = (
        clock.next()?.parse::<i64>().ok()?,
        clock.next()?.parse::<i64>().ok()?,
    );
    let second = clock
        .next()
        .map_or(Some(0.0), |part| part.parse::<f64>().ok())?;
    if !(0..=24).contains(&hour) || !(0..60).contains(&minute) || !(0.0..=60.0).contains(&second) {
        return None;
    }
    let offset = match zone.as_bytes().first() {
        Some(sign @ (b'+' | b'-')) => {
            let digits: String = zone[1..].chars().filter(char::is_ascii_digit).collect();
            let digits: i64 = match digits.len() {
                2 => format!("{digits}00").parse().ok()?,
                4 => digits.parse().ok()?,
                _ => return None,
            };
            let minutes = digits / 100 * 60 + digits % 100;
            if *sign == b'-' { -minutes } else { minutes }
        }
        _ => 0,
    };
    // Số ngày từ 1970, với năm bắt đầu từ tháng 3 để ngày nhuận nằm cuối năm.
    let (y, m) = if month > 2 {
        (year, month - 3)
    } else {
        (year - 1, month + 9)
    };
    let days = 365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + day - 1 - 719_468;
    let seconds = days * 86_400 + hour * 3600 + (minute - offset) * 60;
    Some(seconds * 1000 + (second * 1000.0) as i64)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn understands_the_ways_servers_write_a_deadline() {
        let now = 1_800_000_000_000;
        for (value, expected) in [
            (json!(60), Some(now + 60_000)),
            (json!("3600"), Some(now + 3_600_000)),
            (json!(1_800_000_060), Some(now + 60_000)),
            (json!(1_800_000_060_000_i64), Some(now + 60_000)),
            (json!("2027-01-15T08:00:00Z"), Some(now)),
            (json!("2027-01-15T15:00:01.500+07:00"), Some(now + 1500)),
            (json!("2027-01-15 08:00"), Some(now)),
            (json!("2024-02-29T00:00:00Z"), Some(1_709_164_800_000)),
            (json!("2027-01-15T15:00:00+07"), Some(now)),
            (json!("mai"), None),
            (json!("2027-01-15T9223372036854775807:00:00Z"), None),
            (json!("2027-01-15T08:00:1e300Z"), None),
            (json!("2027-01-15T08:00:00+999999999999999"), None),
            (json!("2027-13-01T00:00:00Z"), None),
            (json!(null), None),
            (json!(-5), None),
        ] {
            assert_eq!(deadline(&value, now), expected, "{value}");
        }
    }
}
