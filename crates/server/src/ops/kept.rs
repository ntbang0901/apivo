//! The backups in the backup folder, and which of them to let go.

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

use jiff::{Timestamp, ZonedDateTime, civil::DateTime, tz::TimeZone};

use super::archive::EXTENSION;

/// One backup in the folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    pub name: String,
    pub path: PathBuf,
    /// Milliseconds since 1970, read from the name: copying a file changes its own times.
    pub at: i64,
    pub bytes: u64,
}

/// `None` for a file this server did not name, which is never touched.
pub fn made_at(name: &str) -> Option<i64> {
    let stamp = name
        .strip_prefix("apivo-")?
        .strip_suffix(EXTENSION)?
        .strip_suffix('.')?;
    let time = DateTime::strptime("%Y%m%d-%H%M%S", stamp).ok()?;
    let zoned = time.to_zoned_datetime(TimeZone::UTC).ok()?;
    Some(zoned.timestamp().as_millisecond())
}

/// Newest first. An unreadable folder holds nothing.
pub fn list(folder: &Path) -> Vec<Kept> {
    let Ok(entries) = fs::read_dir(folder) else {
        return vec![];
    };
    let mut found: Vec<Kept> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let at = made_at(&name)?;
            let bytes = entry.metadata().ok()?.len();
            Some(Kept {
                path: entry.path(),
                name,
                at,
                bytes,
            })
        })
        .collect();
    found.sort_by_key(|one| std::cmp::Reverse(one.at));
    found
}

fn local(at: i64, zone: &TimeZone) -> Option<ZonedDateTime> {
    Some(
        Timestamp::from_millisecond(at)
            .ok()?
            .to_zoned_datetime(zone.clone()),
    )
}

/// Given newest first, those to remove: kept are the newest of each of the last `days` days that
/// have one, then the newest of each of `weeks` earlier weeks.
pub fn surplus<'a>(all: &'a [Kept], days: usize, weeks: usize, zone: &TimeZone) -> Vec<&'a Kept> {
    let (mut kept_days, mut kept_weeks) = (HashSet::new(), HashSet::new());
    let mut daily_weeks = HashSet::new();
    let mut surplus = vec![];
    for one in all {
        let Some(time) = local(one.at, zone) else {
            continue;
        };
        let date = time.date();
        let week = date.iso_week_date();
        let week = (week.year(), week.week());
        if !kept_days.contains(&date) && kept_days.len() < days {
            kept_days.insert(date);
            daily_weeks.insert(week);
        } else if !kept_days.contains(&date)
            && !daily_weeks.contains(&week)
            && !kept_weeks.contains(&week)
            && kept_weeks.len() < weeks
        {
            kept_weeks.insert(week);
        } else {
            surplus.push(one);
        }
    }
    surplus
}

/// Whether a backup should be made now: none yet, the last one over 26 hours old, or today's time
/// has passed since it was made.
pub fn is_due(newest: Option<i64>, now: i64, at: (u8, u8), zone: &TimeZone) -> bool {
    const STALE: i64 = 26 * 60 * 60 * 1000;
    let Some(newest) = newest else {
        return true;
    };
    if now - newest > STALE {
        return true;
    }
    let today = local(now, zone).and_then(|time| {
        let due = time
            .date()
            .at(at.0 as i8, at.1 as i8, 0, 0)
            .to_zoned_datetime(zone.clone())
            .ok()?;
        Some(due.timestamp().as_millisecond())
    });
    today.is_some_and(|due| now >= due && newest < due)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        clock::{DAY, HOUR},
        ops::backup::name_at,
    };

    /// 2026-12-30T12:00:00Z, a Wednesday.
    const NOW: i64 = 1_798_632_000_000;

    fn made(at: i64) -> Kept {
        let name = name_at(at);
        assert_eq!(made_at(&name), Some(at), "{name}");
        Kept {
            path: name.clone().into(),
            name,
            at,
            bytes: 1,
        }
    }

    #[test]
    fn seven_days_and_four_earlier_weeks_are_kept() {
        let all: Vec<Kept> = (0..60).map(|n| made(NOW - n * DAY)).collect();
        let gone = surplus(&all, 7, 4, &TimeZone::UTC);
        let kept: Vec<i64> = all
            .iter()
            .filter(|one| !gone.contains(one))
            .map(|one| (NOW - one.at) / DAY)
            .collect();
        // Seven days back to Thursday, then the Sunday closing each week before theirs.
        assert_eq!(kept, [0, 1, 2, 3, 4, 5, 6, 10, 17, 24, 31]);
    }

    #[test]
    fn only_the_newest_of_a_day_is_kept_and_other_files_are_not_backups() {
        let all = [made(NOW), made(NOW - HOUR)];
        assert_eq!(surplus(&all, 7, 4, &TimeZone::UTC), [&all[1]]);
        for name in [
            "before-1.db",
            "apivo-notes.txt",
            "apivo-2026.apivobackup",
            "team.apivobackup",
        ] {
            assert_eq!(made_at(name), None, "{name}");
        }
    }

    #[test]
    fn a_backup_is_due_at_the_set_hour_or_when_the_last_one_is_old() {
        let zone = TimeZone::UTC;
        // Now is noon; the hour set is three in the morning.
        let due = |newest| is_due(newest, NOW, (3, 0), &zone);
        assert!(due(None));
        assert!(due(Some(NOW - 10 * HOUR)), "made at 2, before the hour");
        assert!(!due(Some(NOW - 8 * HOUR)), "made at 4, after the hour");
        assert!(!is_due(Some(NOW - 10 * HOUR), NOW, (23, 0), &zone));
        assert!(is_due(Some(NOW - 27 * HOUR), NOW, (23, 0), &zone));
    }
}
