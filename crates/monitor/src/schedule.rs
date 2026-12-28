//! Cron schedule in a time zone.
//!
//! The cron library computes wrong times around daylight saving changes when given the zone, so it
//! only sees wall clock time (treated as UTC), and each slot is converted to a real instant here.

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

/// Stop counting past slots here: knowing the exact number beyond this changes nothing.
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
        "a schedule needs five fields: minute, hour, day of month, month and day of week. Got {0}"
    )]
    Fields(usize),
    #[error("{0}")]
    Field(String),
    #[error("cannot read the schedule \"{0}\"")]
    Unreadable(String),
    #[error("this schedule never runs")]
    Never,
    #[error("unknown time zone \"{0}\". Use a name like Asia/Ho_Chi_Minh")]
    Zone(String),
}

/// The slots within a range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slots {
    /// At most [`MOST_SLOTS`].
    pub count: u32,
    /// The latest slot.
    pub last: i64,
}

#[derive(Debug)]
pub struct Schedule {
    cron: Cron,
    zone: TimeZone,
    /// The hour field has `*`: an hour repeated by a daylight saving change runs both times.
    often: bool,
}

/// Time zone name of this machine, `UTC` when unknown.
pub fn local_timezone() -> String {
    iana_time_zone::get_timezone().unwrap_or_else(|_| "UTC".into())
}

impl Schedule {
    /// An empty `timezone` means the zone of the machine running it.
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
            // `2/3` means from 2 onwards in steps of 3. Many people have saved schedules written that way.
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

    /// Slots in `(after, to]`. `None` when there are none.
    pub fn slots(&self, after: i64, to: i64) -> Option<Slots> {
        let mut found = self.between(after, to);
        let mut slots = Slots {
            count: 0,
            last: after,
        };
        for slot in found.by_ref().take(MOST_SLOTS as usize) {
            slots.count += 1;
            // A repeated hour puts two neighbouring slots out of order.
            slots.last = slots.last.max(slot);
        }
        if slots.count == MOST_SLOTS && found.next().is_some() {
            // The latest slot is just before `to`, so search from there instead of walking through all of them.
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

    /// The first `count` slots after `now`. Fewer when the schedule stops firing.
    pub fn next(&self, now: i64, count: usize) -> Vec<i64> {
        // A repeated hour puts a few slots out of order, so take extra before sorting.
        let spare = if self.often { 120 } else { 2 };
        let mut found: Vec<i64> = self.between(now, i64::MAX).take(count + spare).collect();
        found.sort_unstable();
        found.dedup();
        found.truncate(count);
        found
    }

    fn between(&self, after: i64, to: i64) -> impl Iterator<Item = i64> {
        // Covers any daylight saving offset.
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
            // The library keeps the sub-second part of the start instant, but slots fall on whole seconds.
            .map(|found| found.with().subsec_nanosecond(0).build().unwrap_or(found))
            .take_while(move |found| end.is_none_or(|end| *found <= end))
            .flat_map(|found| self.real(found))
            .filter(move |slot| *slot > after && *slot <= to)
    }

    /// The instants that really match wall clock time `wall`: usually one; around a daylight saving
    /// change none, one or two.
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
            // A fixed time that falls in a skipped hour runs as soon as the clock jumps past it.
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
