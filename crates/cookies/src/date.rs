use time::{Date, Month};

/// The end of year 9999 in milliseconds. Anything later cannot be written as a four-digit year in the file.
const LAST: i64 = 253_402_300_799_000;

const MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];

/// `now_ms` plus `seconds`, without overflow. An age of zero or less means expired.
pub(crate) fn after(now_ms: i64, seconds: i64) -> i64 {
    if seconds <= 0 {
        0
    } else {
        now_ms
            .saturating_add(seconds.saturating_mul(1000))
            .min(LAST)
    }
}

/// RFC 6265 section 5.1.1. A time zone in the string is ignored and it is always read as UTC, as the RFC requires.
pub(crate) fn parse(text: &str) -> Option<i64> {
    let (mut time, mut day, mut month, mut year) = (None, None, None, None);
    for token in text.split(is_delimiter).filter(|t| !t.is_empty()) {
        // The order of attempts is part of the algorithm: "21 Jun 09" is day 21, year 09.
        if time.is_none() {
            time = time_of(token);
            if time.is_some() {
                continue;
            }
        }
        if day.is_none() {
            day = leading_number(token, 1, 2);
            if day.is_some() {
                continue;
            }
        }
        if month.is_none() {
            month = month_of(token);
            if month.is_some() {
                continue;
            }
        }
        if year.is_none() {
            year = leading_number(token, 2, 4);
        }
    }
    let (hour, minute, second) = time?;
    let year = match year? {
        y @ 70..=99 => y + 1900,
        y @ 0..=69 => y + 2000,
        y => y,
    };
    if year < 1601 {
        return None;
    }
    let month = Month::try_from(month?).ok()?;
    Date::from_calendar_date(year as i32, month, u8::try_from(day?).ok()?)
        .ok()?
        .with_hms(hour, minute, second)
        .ok()
        .map(|at| at.assume_utc().unix_timestamp())
}

fn is_delimiter(c: char) -> bool {
    matches!(c, '\t' | ' '..='/' | ';'..='@' | '['..='`' | '{'..='~')
}

/// The number at the start of the string, with `min` to `max` digits. Non-digits after it are ignored.
fn leading_number(token: &str, min: usize, max: usize) -> Option<u32> {
    let digits = token.bytes().take_while(u8::is_ascii_digit).count();
    if (min..=max).contains(&digits) {
        token[..digits].parse().ok()
    } else {
        None
    }
}

fn two_digits(token: &str) -> Option<u8> {
    u8::try_from(leading_number(token, 1, 2)?).ok()
}

fn month_of(token: &str) -> Option<u8> {
    let head = token.get(..3)?.to_ascii_lowercase();
    let at = MONTHS.iter().position(|m| *m == head)?;
    u8::try_from(at + 1).ok()
}

fn time_of(token: &str) -> Option<(u8, u8, u8)> {
    let mut fields = token.splitn(3, ':');
    let whole = |field: &str| {
        let number = two_digits(field)?;
        field.bytes().all(|b| b.is_ascii_digit()).then_some(number)
    };
    let hour = whole(fields.next()?)?;
    let minute = whole(fields.next()?)?;
    let second = two_digits(fields.next()?)?;
    (hour < 24 && minute < 60 && second < 60).then_some((hour, minute, second))
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::{OffsetDateTime, macros::format_description};

    fn iso(text: &str) -> Option<String> {
        let at = OffsetDateTime::from_unix_timestamp(parse(text)?).unwrap();
        let layout = format_description!("[year]-[month]-[day]T[hour]:[minute]:[second]");
        Some(at.format(layout).unwrap())
    }

    /// Expected results taken from `parseDate` of `@postman/tough-cookie`.
    #[test]
    fn reads_every_layout_servers_still_send() {
        for (text, want) in [
            ("Wed, 09 Jun 2021 10:18:14 GMT", "2021-06-09T10:18:14"),
            ("Wednesday, 09-Jun-21 10:18:14 GMT", "2021-06-09T10:18:14"),
            ("Wed Jun  9 10:18:14 2021", "2021-06-09T10:18:14"),
            ("Wed, 09-Jun-2021 10:18:14 GMT", "2021-06-09T10:18:14"),
            ("9 jun 70 1:2:3", "1970-06-09T01:02:03"),
            ("9 jun 69 01:02:03", "2069-06-09T01:02:03"),
            ("2021 jun 9 10:18:14", "2021-06-09T10:18:14"),
            ("10:18:14 9 June 2021 +0700", "2021-06-09T10:18:14"),
            ("Jun-09-2021 10:18:14", "2021-06-09T10:18:14"),
            ("9 Jun 1601 1:1:1", "1601-06-09T01:01:01"),
            ("9 Jun 2021 10:18:14.123", "2021-06-09T10:18:14"),
            ("9 Jun 2021 10:18:14abc", "2021-06-09T10:18:14"),
            ("09th Jun 2021 10:18:14", "2021-06-09T10:18:14"),
            ("29 Feb 2020 0:0:0", "2020-02-29T00:00:00"),
            ("9 Jun 021 0:0:0", "2021-06-09T00:00:00"),
            ("9 junk 2021 0:0:0", "2021-06-09T00:00:00"),
            ("2021 9 Jun 10:18:14 99", "2021-06-09T10:18:14"),
            ("21 Jun 09 10:18:14", "2009-06-21T10:18:14"),
            ("Fri, 31 Dec 9999 23:59:59 GMT", "9999-12-31T23:59:59"),
        ] {
            assert_eq!(iso(text).as_deref(), Some(want), "{text}");
        }
    }

    #[test]
    fn refuses_what_is_not_a_date() {
        for text in [
            "",
            "foo",
            "9 Jun 1600 1:1:1",
            "9 Jun 2021 24:00:00",
            "9 Jun 2021 10:60:00",
            "9 Jun 2021 10:18:60",
            "9 Jun 2021 10:18",
            "9 Jun 20210 10:18:14",
            "9 Jun 2021",
            "2021-06-09T10:18:14Z",
            "32 Jun 2021 0:0:0",
            "0 Jun 2021 0:0:0",
            "123 Jun 2021 0:0:0",
            "9 Juxx 2021 0:0:0",
            "9 Jun 2021 010:18:14",
            "31 Feb 2021 10:18:14",
            "9 ộộ 2021 0:0:0",
        ] {
            assert_eq!(iso(text), None, "{text}");
        }
    }

    #[test]
    fn age_never_overflows() {
        assert_eq!(after(100, 5), 5100);
        assert_eq!(after(100, 0), 0);
        assert_eq!(after(100, i64::MAX), LAST);
    }
}
