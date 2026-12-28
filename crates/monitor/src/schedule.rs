//! Lịch dạng cron theo một múi giờ.
//!
//! Thư viện cron tính sai quanh lúc đổi giờ mùa khi đưa múi giờ thẳng cho nó, nên nó chỉ thấy giờ
//! treo tường (coi như UTC), còn mỗi mốc được đổi sang giờ thật ở đây.

use croner::{
    Cron,
    parser::{CronParser, Seconds, Year},
};
use jiff::{
    SignedDuration, Timestamp,
    civil::DateTime,
    tz::{AmbiguousOffset, Offset, TimeZone},
};

use crate::fields;

/// Đếm mốc đã qua tới chừng này là thôi: biết thêm chính xác bao nhiêu không đổi được việc gì.
pub const MOST_SLOTS: u32 = 5000;

const ALIASES: [(&str, &str); 7] = [
    ("@yearly", "0 0 1 1 *"),
    ("@annually", "0 0 1 1 *"),
    ("@monthly", "0 0 1 * *"),
    ("@weekly", "0 0 * * 0"),
    ("@daily", "0 0 * * *"),
    ("@midnight", "0 0 * * *"),
    ("@hourly", "0 * * * *"),
];

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ScheduleError {
    #[error(
        "lịch phải có đúng năm ô: phút, giờ, ngày trong tháng, tháng, thứ trong tuần. Đang có {0} ô"
    )]
    Fields(usize),
    #[error("{0}")]
    Field(String),
    #[error("không đọc được lịch \"{0}\"")]
    Unreadable(String),
    #[error("lịch này không bao giờ tới lượt")]
    Never,
    #[error("không biết múi giờ \"{0}\". Tên đúng có dạng Asia/Ho_Chi_Minh")]
    Zone(String),
}

/// Những mốc trong một khoảng.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slots {
    /// Nhiều nhất [`MOST_SLOTS`].
    pub count: u32,
    /// Mốc muộn nhất.
    pub last: i64,
}

#[derive(Debug)]
pub struct Schedule {
    cron: Cron,
    zone: TimeZone,
    /// Ô giờ có `*`: giờ bị lặp khi đổi giờ mùa thì chạy cả hai lần.
    often: bool,
}

/// Tên múi giờ của máy này, `UTC` khi không biết.
pub fn local_timezone() -> String {
    iana_time_zone::get_timezone().unwrap_or_else(|_| "UTC".into())
}

impl Schedule {
    /// `timezone` trống là giờ của máy đang chạy.
    pub fn parse(cron: &str, timezone: &str) -> Result<Self, ScheduleError> {
        let typed = cron.trim();
        let written = ALIASES
            .iter()
            .find(|(alias, _)| alias.eq_ignore_ascii_case(typed))
            .map_or(typed, |(_, full)| full);
        let parts: Vec<&str> = written.split_whitespace().collect();
        if parts.len() != 5 {
            return Err(ScheduleError::Fields(parts.len()));
        }
        fields::check(&parts).map_err(ScheduleError::Field)?;
        if fields::never_comes(&parts) {
            return Err(ScheduleError::Never);
        }
        let parser = CronParser::builder()
            .seconds(Seconds::Disallowed)
            .year(Year::Disallowed)
            // `2/3` là từ 2 trở đi, cách 3. Nhiều người đã lưu lịch viết như vậy.
            .sloppy_ranges(true)
            .build();
        let cron = parser
            .parse(&parts.join(" "))
            .map_err(|_| ScheduleError::Unreadable(typed.to_owned()))?;
        let zone = match timezone.trim() {
            "" => local_timezone(),
            name => name.to_owned(),
        };
        let zone = TimeZone::get(&zone).map_err(|_| ScheduleError::Zone(zone))?;
        Ok(Self {
            cron,
            zone,
            often: parts[1].contains('*'),
        })
    }

    /// Các mốc trong `(after, to]`. `None` khi không có mốc nào.
    pub fn slots(&self, after: i64, to: i64) -> Option<Slots> {
        let mut found = self.between(after, to);
        let mut slots = Slots {
            count: 0,
            last: after,
        };
        for slot in found.by_ref().take(MOST_SLOTS as usize) {
            slots.count += 1;
            // Giờ bị lặp làm hai mốc liền nhau không theo thứ tự.
            slots.last = slots.last.max(slot);
        }
        if slots.count == MOST_SLOTS && found.next().is_some() {
            // Mốc muộn nhất nằm đâu đó ngay trước `to`, nên tìm từ đó thay vì đi qua hết.
            let mut back = 24 * 60 * 60 * 1000;
            while back < to - after {
                if let Some(last) = self.between(to - back, to).max() {
                    slots.last = last;
                    break;
                }
                back *= 2;
            }
        }
        (slots.count > 0).then_some(slots)
    }

    /// `count` mốc đầu tiên sau `now`. Ít hơn khi lịch không còn tới nữa.
    pub fn next(&self, now: i64, count: usize) -> Vec<i64> {
        // Giờ bị lặp đảo thứ tự vài mốc, nên lấy dư rồi mới xếp.
        let spare = if self.often { 120 } else { 2 };
        let mut found: Vec<i64> = self.between(now, i64::MAX).take(count + spare).collect();
        found.sort_unstable();
        found.dedup();
        found.truncate(count);
        found
    }

    fn between(&self, after: i64, to: i64) -> impl Iterator<Item = i64> {
        // Đủ cho mọi độ lệch khi đổi giờ.
        let pad = SignedDuration::from_hours(3);
        let wall = |at: i64| {
            let at = Timestamp::from_millisecond(at).unwrap_or(Timestamp::MAX);
            self.zone.to_datetime(at)
        };
        let start = wall(after).checked_sub(pad).ok();
        let end = match to {
            i64::MAX => None,
            to => wall(to).checked_add(pad).ok(),
        };
        start
            .into_iter()
            .flat_map(|start| self.cron.iter_after(start))
            // Thư viện giữ nguyên phần lẻ của giây lúc bắt đầu dò, mà mốc theo lịch thì tròn giây.
            .map(|found| found.with().subsec_nanosecond(0).build().unwrap_or(found))
            .take_while(move |found| end.is_none_or(|end| *found <= end))
            .flat_map(|found| self.real(found))
            .filter(move |slot| *slot > after && *slot <= to)
    }

    /// Những lúc thật sự ứng với giờ treo tường `wall`: thường là một, khi đổi giờ mùa thì không, một
    /// hoặc hai.
    fn real(&self, wall: DateTime) -> impl Iterator<Item = i64> {
        let at = |wall: DateTime, offset: Offset| {
            offset
                .to_timestamp(wall)
                .ok()
                .map(Timestamp::as_millisecond)
        };
        let shift = |wall| self.zone.to_ambiguous_timestamp(wall).offset();
        let (first, second) = match shift(wall) {
            AmbiguousOffset::Unambiguous { offset } => (at(wall, offset), None),
            AmbiguousOffset::Fold { before, after } => {
                (at(wall, before), at(wall, after).filter(|_| self.often))
            }
            AmbiguousOffset::Gap { .. } if self.often => (None, None),
            // Giờ cố định rơi vào giờ không tồn tại thì chạy ngay khi đồng hồ nhảy qua.
            AmbiguousOffset::Gap { after, .. } => {
                let found = (1..=180).find_map(|minutes| {
                    let later = wall.checked_add(SignedDuration::from_mins(minutes)).ok()?;
                    let exists = !matches!(shift(later), AmbiguousOffset::Gap { .. });
                    exists.then_some(later)
                });
                (found.and_then(|wall| at(wall, after)), None)
            }
        };
        first.into_iter().chain(second)
    }
}
