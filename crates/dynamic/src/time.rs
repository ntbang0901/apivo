use jiff::{SignedDuration, Timestamp, ZonedDateTime, tz::TimeZone};

use crate::dice::Dice;

const DAY: u64 = 24 * 60 * 60;
const YEAR: u64 = 365 * DAY;

pub const MONTHS: &str = "January|February|March|April|May|June|July|August|September|October|\
    November|December";
pub const WEEKDAYS: &str = "Monday|Tuesday|Wednesday|Thursday|Friday|Saturday|Sunday";

/// Each row: standard offset (minutes), standard time name, daylight time name, the zones using that name.
const ZONES: &str = include_str!("zones.txt");

/// Seconds, rounded.
pub fn timestamp() -> String {
    ((Timestamp::now().as_millisecond() + 500) / 1000).to_string()
}

pub fn iso_timestamp() -> String {
    Timestamp::now()
        .strftime("%Y-%m-%dT%H:%M:%S.%3fZ")
        .to_string()
}

pub fn past(dice: &mut Dice) -> String {
    local(-(dice.int(1, YEAR) as i64))
}

pub fn future(dice: &mut Dice) -> String {
    // Leave a few seconds so the value is still in the future when the request is sent.
    local(dice.int(60, YEAR) as i64)
}

pub fn recent(dice: &mut Dice) -> String {
    local(-(dice.int(0, DAY) as i64))
}

fn local(seconds: i64) -> String {
    let at = Timestamp::now().saturating_add(SignedDuration::from_secs(seconds));
    let at = at.unwrap_or(Timestamp::MAX);
    javascript(&at.to_zoned_datetime(TimeZone::system()), &local_zone())
}

/// The machine's time zone name, such as `Asia/Ho_Chi_Minh`. Empty when unknown.
pub fn local_zone() -> String {
    let zone = std::env::var("TZ")
        .ok()
        .filter(|name| !name.is_empty())
        .or_else(|| iana_time_zone::get_timezone().ok())
        .unwrap_or_default();
    zone.trim_start_matches(':').to_owned()
}

/// Like `Date.prototype.toString()`, the form date variables are returned in.
fn javascript(at: &ZonedDateTime, zone: &str) -> String {
    let name = zone_name(zone, at.offset().seconds() / 60);
    format!("{} ({name})", at.strftime("%a %b %d %Y %H:%M:%S GMT%z"))
}

/// The English name of the time zone. A zone not in the table is written as an offset, such as `GMT+06:00`;
/// the part in parentheses is only for reading, `new Date()` ignores it. `offset` is in minutes.
pub fn zone_name(zone: &str, offset: i32) -> String {
    let found = ZONES.lines().find_map(|line| {
        let mut fields = line.splitn(4, ';');
        let standard_offset: i32 = fields.next()?.parse().ok()?;
        let (standard, summer) = (fields.next()?, fields.next()?);
        if !fields.next()?.split(' ').any(|name| name == zone) {
            return None;
        }
        Some(if offset == standard_offset {
            standard
        } else {
            summer
        })
    });
    let sign = if offset < 0 { '-' } else { '+' };
    let minutes = offset.abs();
    found.map_or_else(
        || format!("GMT{sign}{:02}:{:02}", minutes / 60, minutes % 60),
        str::to_owned,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::tz::Offset;

    /// Expected values come from `new Date(…).toString()` in Node with the matching TZ environment variable.
    #[test]
    fn dates_print_like_javascript() {
        for (zone, minutes, epoch, want) in [
            (
                "Asia/Ho_Chi_Minh",
                420,
                1_768_478_400,
                "Thu Jan 15 2026 19:00:00 GMT+0700 (Indochina Time)",
            ),
            (
                "America/New_York",
                -300,
                1_768_478_400,
                "Thu Jan 15 2026 07:00:00 GMT-0500 (Eastern Standard Time)",
            ),
            (
                "America/New_York",
                -240,
                1_784_116_800,
                "Wed Jul 15 2026 08:00:00 GMT-0400 (Eastern Daylight Time)",
            ),
            (
                "America/Santiago",
                -180,
                1_768_478_400,
                "Thu Jan 15 2026 09:00:00 GMT-0300 (Chile Summer Time)",
            ),
            (
                "Asia/Kolkata",
                330,
                1_768_478_400,
                "Thu Jan 15 2026 17:30:00 GMT+0530 (India Standard Time)",
            ),
            (
                "Asia/Urumqi",
                360,
                1_768_478_400,
                "Thu Jan 15 2026 18:00:00 GMT+0600 (GMT+06:00)",
            ),
            (
                "UTC",
                0,
                1_767_225_600,
                "Thu Jan 01 2026 00:00:00 GMT+0000 (Coordinated Universal Time)",
            ),
        ] {
            let offset = Offset::from_seconds(minutes * 60).unwrap();
            let at = Timestamp::from_second(epoch).unwrap();
            let at = at.to_zoned_datetime(offset.to_time_zone());
            assert_eq!(javascript(&at, zone), want);
        }
    }
}
