//! The settings the owner may change from the app: how long things are kept and how long a sign-in
//! lasts. What could open a door wider (where the server listens, TLS, its address, proxies, mail)
//! stays in `server.yaml`, so a stolen session cannot widen the way in.

use apivo_wire::{Days, ServerSettings, SettingFrom};
use rusqlite::{Connection, OptionalExtension, params};

use super::status::REMIND;
use crate::{
    clock::DAY,
    config::{Config, KeepDays, Session},
    data::Tx,
    door::error::Trouble,
};

const HISTORY: &str = "keep.history";
const AUDIT: &str = "keep.audit";
const IDLE: &str = "session.idleDays";
const MAX: &str = "session.maxDays";
const LONGEST: i64 = 3650;

/// What the server goes by now.
#[derive(Clone, Copy, Debug)]
pub struct InForce {
    pub keep: KeepDays,
    pub session: Session,
}

/// Days asked for; an absent one is left as it is.
#[derive(Clone, Copy, Debug, Default)]
pub struct Change {
    pub history: Option<i64>,
    pub audit: Option<i64>,
    pub session_idle: Option<i64>,
    pub session_max: Option<i64>,
    pub remind: Option<bool>,
}

fn stored(db: &Connection, key: &str) -> Result<Option<i64>, Trouble> {
    let value: Option<String> = db
        .query_row("SELECT value FROM setting WHERE key = ?1", [key], |r| {
            r.get(0)
        })
        .optional()?;
    Ok(value.and_then(|value| value.parse().ok()))
}

fn days(db: &Connection, key: &str, file: i64, usual: i64) -> Result<Days, Trouble> {
    Ok(match stored(db, key)? {
        Some(days) => Days {
            days,
            from: SettingFrom::App,
        },
        None => Days {
            days: file,
            from: match file == usual {
                true => SettingFrom::Default,
                false => SettingFrom::File,
            },
        },
    })
}

pub fn read(db: &Connection, config: &Config) -> Result<ServerSettings, Trouble> {
    let (keep, session) = (KeepDays::default(), Session::default());
    Ok(ServerSettings {
        history: days(db, HISTORY, config.keep.history, keep.history)?,
        audit: days(db, AUDIT, config.keep.audit, keep.audit)?,
        session_idle: days(db, IDLE, config.session.idle_days, session.idle_days)?,
        session_max: days(db, MAX, config.session.max_days, session.max_days)?,
        would_drop: None,
    })
}

pub fn in_force(db: &Connection, config: &Config) -> Result<InForce, Trouble> {
    let all = read(db, config)?;
    Ok(InForce {
        keep: KeepDays {
            history: all.history.days,
            audit: all.audit.days,
        },
        session: Session {
            idle_days: all.session_idle.days,
            max_days: all.session_max.days,
        },
    })
}

fn check(wanted: &Change, now: &ServerSettings) -> Result<(), Trouble> {
    let asked = [
        ("history", wanted.history),
        ("audit", wanted.audit),
        ("sessionIdle", wanted.session_idle),
        ("sessionMax", wanted.session_max),
    ];
    for (field, days) in asked {
        if days.is_some_and(|days| !(1..=LONGEST).contains(&days)) {
            return Err(Trouble::invalid_field(
                field,
                format!("days must be between 1 and {LONGEST}"),
            ));
        }
    }
    let idle = wanted.session_idle.unwrap_or(now.session_idle.days);
    let longest = wanted.session_max.unwrap_or(now.session_max.days);
    if longest < idle {
        return Err(Trouble::invalid_field(
            "sessionMax",
            "a sign-in cannot last longer unused than it lasts altogether",
        ));
    }
    Ok(())
}

/// Earlier versions the next cleanup would remove if history were kept `days` days.
pub fn would_drop(db: &Connection, now: i64, days: i64) -> Result<i64, Trouble> {
    // The next cleanup marks today first, so without an older mark it cuts at where things are now.
    let before: i64 = db.query_row(
        "SELECT ifnull((SELECT seq FROM day WHERE day >= ?1 ORDER BY day LIMIT 1),
                       (SELECT seq FROM meta))",
        [now / DAY - days],
        |row| row.get(0),
    )?;
    // The rule of `clean::forget_versions`: each item keeps its last version before the mark.
    Ok(db.query_row(
        "SELECT count(*) FROM item_version v WHERE v.seq <= ?1
           AND EXISTS (SELECT 1 FROM item_version n WHERE n.workspace = v.workspace AND n.item = v.item
                       AND n.seq > v.seq AND n.seq <= ?1)
           AND NOT EXISTS (SELECT 1 FROM version_pin p WHERE p.workspace = v.workspace AND p.seq = v.seq)",
        [before],
        |row| row.get(0),
    )?)
}

/// Checks and stores what was asked, and returns how things stand then.
pub fn change(
    tx: &Tx,
    config: &Config,
    wanted: &Change,
    by: &str,
) -> Result<ServerSettings, Trouble> {
    check(wanted, &read(tx.db, config)?)?;
    let numbers = [
        (HISTORY, wanted.history),
        (AUDIT, wanted.audit),
        (IDLE, wanted.session_idle),
        (MAX, wanted.session_max),
    ];
    let values = numbers
        .iter()
        .filter_map(|(key, days)| Some((*key, days.as_ref()?.to_string())))
        .chain(wanted.remind.map(|remind| (REMIND, remind.to_string())));
    for (key, value) in values {
        tx.db.execute(
            "INSERT INTO setting (key, value, by, at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (key) DO UPDATE SET value = ?2, by = ?3, at = ?4",
            params![key, value, by, tx.now],
        )?;
    }
    if wanted.session_idle.is_some() || wanted.session_max.is_some() {
        shorten(tx, in_force(tx.db, config)?.session)?;
    }
    read(tx.db, config)
}

/// A shorter limit also ends the sign-ins already made, not only the next ones.
fn shorten(tx: &Tx, session: Session) -> Result<(), Trouble> {
    tx.db.execute(
        "UPDATE credential SET expires_at = min(expires_at, created_at + ?1,
             ifnull(used_at, created_at) + ?2)
         WHERE kind = 'session' AND revoked_at IS NULL AND expires_at IS NOT NULL",
        params![session.max_days * DAY, session.idle_days * DAY],
    )?;
    Ok(())
}
