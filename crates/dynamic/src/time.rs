use chrono::{DateTime, Local, SecondsFormat, TimeDelta, TimeZone, Utc};

use crate::dice::Dice;

const DAY: u64 = 24 * 60 * 60;
const YEAR: u64 = 365 * DAY;

pub const MONTHS: &str = "January|February|March|April|May|June|July|August|September|October|\
    November|December";
pub const WEEKDAYS: &str = "Monday|Tuesday|Wednesday|Thursday|Friday|Saturday|Sunday";

/// Mỗi dòng: độ lệch giờ chuẩn (phút), tên giờ chuẩn, tên giờ mùa hè, các múi giờ dùng tên đó.
const ZONES: &str = include_str!("zones.txt");

/// Giây, làm tròn như Postman.
pub fn timestamp() -> String {
    ((Utc::now().timestamp_millis() + 500) / 1000).to_string()
}

pub fn iso_timestamp() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true)
}

pub fn past(dice: &mut Dice) -> String {
    local(-(dice.int(1, YEAR) as i64))
}

pub fn future(dice: &mut Dice) -> String {
    // Chừa vài giây để giá trị vẫn nằm trong tương lai khi request được gửi đi.
    local(dice.int(60, YEAR) as i64)
}

pub fn recent(dice: &mut Dice) -> String {
    local(-(dice.int(0, DAY) as i64))
}

fn local(seconds: i64) -> String {
    let at = Local::now() + TimeDelta::seconds(seconds);
    let zone = std::env::var("TZ")
        .ok()
        .filter(|name| !name.is_empty())
        .or_else(|| iana_time_zone::get_timezone().ok())
        .unwrap_or_default();
    javascript(&at, zone.trim_start_matches(':'))
}

/// Giống `Date.prototype.toString()`, dạng mà Postman trả về cho các biến ngày.
fn javascript<Z: TimeZone>(at: &DateTime<Z>, zone: &str) -> String
where
    Z::Offset: std::fmt::Display,
{
    let offset = at.format("%z").to_string();
    let name = zone_name(zone, &offset);
    at.format("%a %b %d %Y %H:%M:%S GMT%z").to_string() + &format!(" ({name})")
}

/// Tên tiếng Anh của múi giờ. Múi giờ không có trong bảng thì ghi độ lệch, như `GMT+06:00`;
/// phần trong ngoặc chỉ để đọc, `new Date()` bỏ qua nó.
fn zone_name(zone: &str, offset: &str) -> String {
    let (hours, minutes) = offset.split_at(3);
    let found = ZONES.lines().find_map(|line| {
        let mut fields = line.splitn(4, ';');
        let standard_offset: i32 = fields.next()?.parse().ok()?;
        let (standard, summer) = (fields.next()?, fields.next()?);
        if !fields.next()?.split(' ').any(|name| name == zone) {
            return None;
        }
        let sign = if offset.starts_with('-') { -1 } else { 1 };
        let total = sign * (hours[1..].parse::<i32>().ok()? * 60 + minutes.parse::<i32>().ok()?);
        Some(if total == standard_offset {
            standard
        } else {
            summer
        })
    });
    found.map_or_else(|| format!("GMT{hours}:{minutes}"), str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::FixedOffset;

    /// Mong đợi lấy từ `new Date(…).toString()` của Node với biến môi trường TZ tương ứng.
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
            let offset = FixedOffset::east_opt(minutes * 60).unwrap();
            let at = offset.timestamp_opt(epoch, 0).unwrap();
            assert_eq!(javascript(&at, zone), want);
        }
    }
}
