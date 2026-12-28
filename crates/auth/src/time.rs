use std::time::{SystemTime, UNIX_EPOCH};

/// Seconds since 1970. A clock set before 1970 counts as 0.
pub fn seconds(now: SystemTime) -> u64 {
    now.duration_since(UNIX_EPOCH)
        .map_or(0, |past| past.as_secs())
}

/// `20130524T000000Z`, in UTC.
pub fn compact(now: SystemTime) -> String {
    let (date, [hour, minute, second]) = split(now);
    format!("{date}T{hour:02}{minute:02}{second:02}Z")
}

/// `20140321T19:34:21+0000`, in UTC.
pub fn with_colons(now: SystemTime) -> String {
    let (date, [hour, minute, second]) = split(now);
    format!("{date}T{hour:02}:{minute:02}:{second:02}+0000")
}

fn split(now: SystemTime) -> (String, [u64; 3]) {
    let seconds = seconds(now);
    let (year, month, day) = civil(seconds / 86_400);
    let time = [seconds / 3600 % 24, seconds / 60 % 60, seconds % 60];
    (format!("{year:04}{month:02}{day:02}"), time)
}

/// Turns a day count since 1970 into a calendar date.
///
/// The year is counted from March, which puts the leap day at the end of the year with no special case.
fn civil(days: u64) -> (u64, u64, u64) {
    const DAYS_IN_400_YEARS: u64 = 146_097;
    let days = days + 719_468;
    let era = days / DAYS_IN_400_YEARS;
    let day = days % DAYS_IN_400_YEARS;
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let shifted = (5 * day + 2) / 153;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = era * 400 + year + u64::from(month <= 2);
    (year, month, day - (153 * shifted + 2) / 5 + 1)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn formats_known_moments() {
        // Expected results come from `date -u -r <seconds>`.
        for (seconds, expected) in [
            (0, "19700101T000000Z"),
            (951_782_399, "20000228T235959Z"),
            (951_782_400, "20000229T000000Z"),
            (1_700_000_000, "20231114T221320Z"),
            (1_709_251_199, "20240229T235959Z"),
            (1_735_689_599, "20241231T235959Z"),
            (1_735_689_600, "20250101T000000Z"),
            (4_107_542_400, "21000301T000000Z"),
        ] {
            assert_eq!(compact(UNIX_EPOCH + Duration::from_secs(seconds)), expected);
        }
        assert_eq!(
            with_colons(UNIX_EPOCH + Duration::from_secs(1_395_430_461)),
            "20140321T19:34:21+0000"
        );
    }
}
