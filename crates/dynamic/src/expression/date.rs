use jiff::{
    SignedDuration, Timestamp,
    civil::{DateTime, Time},
    fmt::temporal::{DateTimeParser, Pieces},
    tz::{AmbiguousOffset, Offset, TimeZone},
};

/// Numbers from here up are milliseconds; as seconds they would be the year 5138.
const MILLIS_FROM: i64 = 100_000_000_000;

/// The tokens in moment's notation, longest first so that `MM` is not read as two `M`.
/// Tokens that need computation are in [`write`].
const TOKENS: &[(&str, &str)] = &[
    ("YYYY", "%Y"),
    ("SSS", "%3f"),
    ("MM", "%m"),
    ("DD", "%d"),
    ("HH", "%H"),
    ("hh", "%I"),
    ("mm", "%M"),
    ("ss", "%S"),
    ("M", "%-m"),
    ("D", "%-d"),
    ("H", "%-H"),
    ("h", "%-I"),
    ("m", "%-M"),
    ("s", "%-S"),
    ("A", "%p"),
    ("a", "%P"),
];

const EPOCH: DateTime = DateTime::constant(1970, 1, 1, 0, 0, 0, 0);

/// `zone` is `UTC`, an offset such as `+07:00`, or empty for this machine's time.
pub(super) fn format(text: &str, pattern: &str, zone: &str) -> Result<String, String> {
    let unreadable = || {
        "the value is not a time. Use seconds, milliseconds or the form 2026-01-31T08:00:00Z"
            .to_owned()
    };
    let utc = read(text.trim(), &TimeZone::system()).ok_or_else(unreadable)?;
    let offset = match zone.trim() {
        "" => TimeZone::system().to_offset(instant(utc)),
        "UTC" | "utc" | "Z" => Offset::UTC,
        zone => DateTimeParser::new()
            .parse_time_zone(zone)
            .and_then(|zone| zone.to_fixed_offset())
            .map_err(|_| format!("unknown time zone {zone}; use UTC or +07:00"))?,
    };
    let local = utc.checked_add(seconds(offset)).map_err(|_| unreadable())?;
    Ok(write(local, utc, offset, pattern))
}

/// The UTC time of `text`. Kept as a date and time because `Timestamp` stops before 9999-12-31, a date often used to
/// mean "never".
fn read(text: &str, here: &TimeZone) -> Option<DateTime> {
    if let Ok(number) = text.parse::<i64>() {
        let since = if number.abs() >= MILLIS_FROM {
            SignedDuration::from_millis(number)
        } else {
            SignedDuration::from_secs(number)
        };
        return EPOCH.checked_add(since).ok();
    }
    let (written, offset) = match Pieces::parse(text) {
        Ok(pieces) => (
            pieces
                .date()
                .to_datetime(pieces.time().unwrap_or(Time::MIN)),
            pieces.to_numeric_offset(),
        ),
        // Single-digit month, day or hour.
        Err(_) => {
            let text = text.replacen(' ', "T", 1);
            let read = |layout| DateTime::strptime(layout, &text).ok();
            let found = read("%Y-%m-%dT%H:%M:%S%.f").or_else(|| read("%Y-%m-%d"))?;
            (found, None)
        }
    };
    let offset = offset.unwrap_or_else(|| match here.to_ambiguous_timestamp(written).offset() {
        AmbiguousOffset::Unambiguous { offset } => offset,
        // A repeated hour takes the first one. A skipped hour carries on as if the clock had not jumped, like `new Date()`.
        AmbiguousOffset::Gap { before, .. } | AmbiguousOffset::Fold { before, .. } => before,
    });
    written.checked_sub(seconds(offset)).ok()
}

fn seconds(offset: Offset) -> SignedDuration {
    SignedDuration::from_secs(offset.seconds().into())
}

/// Only used to ask for the zone offset, so instants too far away are pulled back to the furthest one.
fn instant(utc: DateTime) -> Timestamp {
    let far = if utc < EPOCH {
        Timestamp::MIN
    } else {
        Timestamp::MAX
    };
    Offset::UTC.to_timestamp(utc).unwrap_or(far)
}

fn write(local: DateTime, utc: DateTime, offset: Offset, pattern: &str) -> String {
    let since = utc.duration_since(EPOCH);
    let shift = |between: &str| {
        let minutes = offset.seconds() / 60;
        let sign = if minutes < 0 { '-' } else { '+' };
        let minutes = minutes.abs();
        format!("{sign}{:02}{between}{:02}", minutes / 60, minutes % 60)
    };
    let mut out = String::new();
    let mut rest = pattern;
    while let Some(letter) = rest.chars().next() {
        if let Some((plain, after)) = rest.strip_prefix('[').and_then(|text| text.split_once(']')) {
            out.push_str(plain);
            rest = after;
        } else if let Some((token, code)) = TOKENS.iter().find(|(token, _)| rest.starts_with(token))
        {
            out.push_str(&local.strftime(code).to_string());
            rest = &rest[token.len()..];
        } else {
            let (value, length) = match letter {
                'Y' if rest.starts_with("YY") => {
                    (format!("{:02}", local.year().rem_euclid(100)), 2)
                }
                'Z' if rest.starts_with("ZZ") => (shift(""), 2),
                'Z' => (shift(":"), 1),
                'X' => (since.as_millis().div_euclid(1000).to_string(), 1),
                'x' => (since.as_millis().to_string(), 1),
                letter => (letter.to_string(), letter.len_utf8()),
            };
            out.push_str(&value);
            rest = &rest[length..];
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str, zone: &str) -> Option<String> {
        let utc = read(text, &TimeZone::get(zone).unwrap())?;
        Some(write(utc, utc, Offset::UTC, "YYYY-MM-DDTHH:mm:ss.SSS"))
    }

    #[test]
    fn dates_are_read_in_every_usual_layout() {
        for (text, want) in [
            ("2026-01-31T08:00:00Z", "2026-01-31T08:00:00.000"),
            ("2026-01-31T08:00:00.5+07:00", "2026-01-31T01:00:00.500"),
            ("2026-01-31 08:00:00", "2026-01-31T01:00:00.000"),
            ("2026-01-31T08:00", "2026-01-31T01:00:00.000"),
            ("2026-1-5", "2026-01-04T17:00:00.000"),
            ("2026-1-5 8:3:1", "2026-01-05T01:03:01.000"),
            ("0", "1970-01-01T00:00:00.000"),
            ("-1", "1969-12-31T23:59:59.000"),
            ("1768478400", "2026-01-15T12:00:00.000"),
            ("1768478400123", "2026-01-15T12:00:00.123"),
            ("9999-12-31T23:59:59Z", "9999-12-31T23:59:59.000"),
            ("9999-12-31", "9999-12-30T17:00:00.000"),
        ] {
            assert_eq!(
                at(text, "Asia/Ho_Chi_Minh").as_deref(),
                Some(want),
                "{text}"
            );
        }
        for text in [
            "",
            "hôm nay",
            "2026-02-30",
            "2026-13-01",
            "08:00",
            "9223372036854775807",
        ] {
            assert_eq!(at(text, "Asia/Ho_Chi_Minh"), None, "{text}");
        }
    }

    #[test]
    fn a_local_time_around_a_clock_change_is_read_like_javascript() {
        for (text, want) in [
            ("2026-03-08 02:30:00", "2026-03-08T07:30:00.000"),
            ("2026-11-01 01:30:00", "2026-11-01T05:30:00.000"),
        ] {
            assert_eq!(
                at(text, "America/New_York").as_deref(),
                Some(want),
                "{text}"
            );
        }
    }

    #[test]
    fn far_dates_and_offsets_are_written_in_full() {
        let pattern = "YYYY YY M/D H:m:s h hh a A SSS Z ZZ X x [YYYY]";
        for (text, zone, want) in [
            (
                "9999-12-31T09:05:07Z",
                "+07:00",
                "9999 99 12/31 16:5:7 4 04 pm PM 000 +07:00 +0700 253402247107 253402247107000 YYYY",
            ),
            (
                "1901-02-03T00:00:00.25Z",
                "-03:30",
                "1901 01 2/2 20:30:0 8 08 pm PM 250 -03:30 -0330 -2174601600 -2174601599750 YYYY",
            ),
        ] {
            assert_eq!(format(text, pattern, zone).unwrap(), want);
        }
    }
}
