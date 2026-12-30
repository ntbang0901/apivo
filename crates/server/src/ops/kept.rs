//! The backups in the backup folder, and which of them to let go.

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use jiff::{Timestamp, ZonedDateTime, civil::DateTime, tz::TimeZone};
use rusqlite::{Connection, OpenFlags};

use super::archive::EXTENSION;
use crate::{clock::utc, config::Config, data::open::SERVER_DB, door::error::Trouble, random};

/// The backup folder as one server sees it. Several servers may keep their backups in one folder,
/// so each names its own and never touches the others.
#[derive(Clone, Debug)]
pub struct Shelf {
    pub folder: PathBuf,
    /// The start of the server's ID, enough to tell apart the servers of one team.
    server: String,
}

/// One backup in the folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    pub name: String,
    pub path: PathBuf,
    /// Milliseconds since 1970, read from the name: copying a file changes its own times.
    pub at: i64,
    pub bytes: u64,
}

/// The server's own ID, which stays when its address changes and when it is restored.
pub fn server_id(data: &Path) -> Result<String, Trouble> {
    let db = Connection::open_with_flags(data.join(SERVER_DB), OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    db.busy_timeout(Duration::from_secs(5))?;
    Ok(db.query_row("SELECT server FROM meta", [], |r| r.get(0))?)
}

/// What the names of one server's files share.
fn short(server: &str) -> &str {
    server.get(..8).unwrap_or(server)
}

/// How the names of a server's files start until they are whole. What a killed run leaves is found by
/// it and removed by the next backup.
pub fn unfinished(server: &str) -> String {
    format!(".apivo-{}-", short(server))
}

impl Shelf {
    pub fn new(folder: PathBuf, server: &str) -> Self {
        Self {
            folder,
            server: short(server).to_owned(),
        }
    }

    pub fn of(data: &Path, config: &Config) -> Result<Self, Trouble> {
        Ok(Self::new(config.backups_in(data), &server_id(data)?))
    }

    /// Every server's, to look at when the database that knows the ID cannot be read.
    pub fn whole(folder: PathBuf) -> Self {
        Self::new(folder, "")
    }

    /// The file name of a backup made at `now`. UTC, so names sort in the order they were made.
    pub fn name_at(&self, now: i64) -> String {
        let time = utc(now).replace(['-', ':'], "");
        let time = time.split('.').next().unwrap_or_default().replace('T', "-");
        format!("apivo-{}-{time}.{EXTENSION}", self.server)
    }

    /// The name of a backup that only passes through the folder, on its way to somewhere else.
    pub fn passing_name(&self) -> Result<String, Trouble> {
        let start = unfinished(&self.server);
        Ok(format!("{start}{}.part", random::hex_id::<8>()?))
    }

    /// `None` for a file this server did not name, which is never touched.
    fn made_at(&self, name: &str) -> Option<i64> {
        let (server, stamp) = name.strip_prefix("apivo-")?.split_once('-')?;
        if !self.server.is_empty() && self.server != server {
            return None;
        }
        let stamp = stamp.strip_suffix(EXTENSION)?.strip_suffix('.')?;
        let time = DateTime::strptime("%Y%m%d-%H%M%S", stamp).ok()?;
        let zoned = time.to_zoned_datetime(TimeZone::UTC).ok()?;
        Some(zoned.timestamp().as_millisecond())
    }

    /// Newest first. An unreadable folder holds nothing.
    pub fn list(&self) -> Vec<Kept> {
        let Ok(entries) = fs::read_dir(&self.folder) else {
            return vec![];
        };
        let mut found: Vec<Kept> = entries
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().into_string().ok()?;
                let at = self.made_at(&name)?;
                let about = entry.metadata().ok()?;
                about.is_file().then(|| Kept {
                    path: entry.path(),
                    name,
                    at,
                    bytes: about.len(),
                })
            })
            .collect();
        found.sort_by_key(|one| std::cmp::Reverse(one.at));
        found
    }

    /// The last one made. One dated after `now` was made while the clock was wrong, and says
    /// nothing about how old the newest is.
    pub fn newest(&self, now: i64) -> Option<Kept> {
        self.list().into_iter().find(|one| one.at <= now)
    }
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
    use crate::clock::{DAY, HOUR};

    /// 2026-12-30T12:00:00Z, a Wednesday.
    const NOW: i64 = 1_798_632_000_000;

    fn shelf() -> Shelf {
        Shelf::new("backups".into(), "0123456789abcdef")
    }

    fn made(at: i64) -> Kept {
        let name = shelf().name_at(at);
        assert_eq!(shelf().made_at(&name), Some(at), "{name}");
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
            "apivo-20261230-120000.apivobackup",
            "apivo-89abcdef-20261230-120000.apivobackup",
        ] {
            assert_eq!(shelf().made_at(name), None, "{name}");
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
