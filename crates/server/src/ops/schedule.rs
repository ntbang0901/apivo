//! Backups made without anyone remembering to: nightly, opened once a week, and thinned out.

use std::{fs, path::Path};

use jiff::tz::TimeZone;

use super::{
    backup, check,
    kept::{self, Kept, Shelf},
    record::{Failure, Record, Tried},
};
use crate::{app::App, config::Config, door::error::Trouble};

const WEEK: i64 = 7 * 24 * 60 * 60 * 1000;
/// A backup that failed is not tried again at once.
const AGAIN: i64 = 60 * 60 * 1000;

/// Called every minute; does nothing until something is due.
pub async fn tick(app: &App) -> Result<(), Trouble> {
    if !app.config.backup.enabled {
        return Ok(());
    }
    let (data, config, now) = (app.store.dir.clone(), app.config.clone(), app.clock.now());
    let full = app.disk.is_full(&config.backups_in(&data)) || app.disk.is_full(&data);
    tokio::task::spawn_blocking(move || run(&data, &config, now, full))
        .await
        .map_err(|error| Trouble::Internal(error.to_string()))?
}

fn run(data: &Path, config: &Config, now: i64, full: bool) -> Result<(), Trouble> {
    let shelf = Shelf::of(data, config)?;
    let zone = TimeZone::system();
    let mut record = Record::read(data);
    let newest = shelf.newest(now).map(|one| one.at);
    let waiting = record
        .failure
        .as_ref()
        .is_some_and(|failure| (0..AGAIN).contains(&(now - failure.at)));
    if waiting || !kept::is_due(newest, now, config.backup.at, &zone) {
        return Ok(());
    }
    if full {
        return fail(
            data,
            record,
            now,
            "the disk is almost full, so no backup was made",
        );
    }
    let name = shelf.name_at(now);
    let target = shelf.folder.join(&name);
    if let Err(error) = backup::make(data, &target, now) {
        return fail(data, record, now, &error.to_string());
    }
    record.failure = None;
    // Written while the clock was wrong, and would hide what is found out today.
    record.tried.retain(|_, one| one.at <= now);
    let due = record.last_try().is_none_or(|at| now - at >= WEEK);
    if due || record.is_broken() {
        let checked = check::check(&target, None);
        let sound = checked.is_ok();
        record.tried.insert(name, Tried { at: now, sound });
        if let Err(error) = checked {
            let message = format!("the newest backup does not open: {error}");
            return fail(data, record, now, &message);
        }
    }
    let mut all = shelf.list();
    // One dated in the future would take the place of today's.
    all.retain(|one| one.at <= now);
    let stuck = match record.is_broken() {
        true => None,
        false => remove(kept::surplus(
            &all,
            config.backup.days,
            config.backup.weeks,
            &zone,
        )),
    };
    record
        .tried
        .retain(|name, _| shelf.folder.join(name).exists());
    match stuck {
        Some(stuck) => fail(
            data,
            record,
            now,
            &format!("an old backup could not be removed: {stuck}"),
        ),
        None => record.write(data),
    }
}

/// Removes all it can, and says what went wrong with the last one it could not.
fn remove(surplus: Vec<&Kept>) -> Option<String> {
    let mut stuck = None;
    for old in surplus {
        if let Err(error) = fs::remove_file(&old.path) {
            stuck = Some(format!("{}: {error}", old.path.display()));
        }
    }
    stuck
}

fn fail(data: &Path, mut record: Record, now: i64, message: &str) -> Result<(), Trouble> {
    record.failure = Some(Failure {
        at: now,
        message: message.into(),
    });
    record.write(data)?;
    Err(Trouble::conflict(&format!("automatic backup: {message}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_backup_that_cannot_be_removed_does_not_keep_the_others() {
        let dir = tempfile::tempdir().unwrap();
        let old = |name: &str| Kept {
            name: name.into(),
            path: dir.path().join(name),
            at: 0,
            bytes: 0,
        };
        let (stuck, next) = (old("stuck"), old("next"));
        // A folder is not removed as a file.
        fs::create_dir(&stuck.path).unwrap();
        fs::write(&next.path, "").unwrap();
        let said = remove(vec![&stuck, &next]).unwrap();
        assert!(said.contains("stuck"), "{said}");
        assert!(!next.path.exists());
    }
}
