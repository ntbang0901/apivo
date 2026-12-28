//! The append-only audit log, written in the same transaction as what it records. Never a token or
//! a value
//! in `detail`.

mod read;

use std::{
    collections::HashMap,
    sync::{Mutex, PoisonError},
};

use rusqlite::{Connection, params};
use serde_json::Value;

pub use read::endpoints;

use crate::{data::Writer, door::error::Trouble};

const MINUTE: i64 = 60_000;

/// Something worth recording.
pub struct Entry<'a> {
    pub team: Option<&'a str>,
    pub actor: Option<&'a str>,
    pub credential: Option<&'a str>,
    pub ip: Option<&'a str>,
    pub act: &'a str,
    /// In the form `kind:id`, for example `workspace:w-1`.
    pub place: &'a str,
    pub allowed: bool,
    pub times: i64,
    pub detail: Value,
}

impl Default for Entry<'_> {
    fn default() -> Self {
        Self {
            team: None,
            actor: None,
            credential: None,
            ip: None,
            act: "",
            place: "",
            allowed: true,
            times: 1,
            detail: Value::Null,
        }
    }
}

pub fn write(db: &Connection, at: i64, entry: &Entry) -> Result<(), Trouble> {
    db.prepare_cached(
        "INSERT INTO audit (at, team, actor, credential, ip, act, place, allowed, times, detail)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
    )?
    .execute(params![
        at,
        entry.team,
        entry.actor,
        entry.credential,
        entry.ip,
        entry.act,
        entry.place,
        entry.allowed,
        entry.times,
        entry.detail.to_string(),
    ])?;
    Ok(())
}

const FLUSHED: usize = 10_000;

/// One refused call, before grouping.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Refusal {
    pub actor: Option<String>,
    pub credential: Option<String>,
    pub team: Option<String>,
    pub ip: Option<String>,
    pub act: String,
    pub place: String,
}

/// Refused calls are grouped in memory by person, action and minute, and each group becomes one row
/// with `times`: someone probing permissions cannot fill the disk.
#[derive(Default)]
pub struct Denials(Mutex<HashMap<Group, (Refusal, i64)>>);

/// Person, action and minute.
type Group = (Option<String>, String, i64);

impl Denials {
    pub fn note(&self, now: i64, refusal: &Refusal) {
        let key = (refusal.actor.clone(), refusal.act.clone(), now / MINUTE);
        let mut pending = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if pending.len() >= FLUSHED && !pending.contains_key(&key) {
            return;
        }
        pending.entry(key).or_insert_with(|| (refusal.clone(), 0)).1 += 1;
    }

    /// Writes the minutes that are wholly past `now`.
    pub async fn flush(&self, writer: &Writer, now: i64) -> Result<(), Trouble> {
        let due: Vec<(i64, Refusal, i64)> = {
            let mut pending = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            let keys: Vec<_> = pending
                .keys()
                .filter(|key| key.2 < now / MINUTE)
                .cloned()
                .collect();
            keys.into_iter()
                .filter_map(|key| {
                    let (refusal, times) = pending.remove(&key)?;
                    Some((key.2 * MINUTE, refusal, times))
                })
                .collect()
        };
        if due.is_empty() {
            return Ok(());
        }
        writer
            .run(move |tx| {
                for (at, refusal, times) in &due {
                    let entry = Entry {
                        team: refusal.team.as_deref(),
                        actor: refusal.actor.as_deref(),
                        credential: refusal.credential.as_deref(),
                        ip: refusal.ip.as_deref(),
                        act: &refusal.act,
                        place: &refusal.place,
                        allowed: false,
                        times: *times,
                        detail: Value::Null,
                    };
                    write(tx.db, *at, &entry)?;
                }
                Ok(())
            })
            .await
    }
}
