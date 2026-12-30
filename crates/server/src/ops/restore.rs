//! Puts a backup into an empty data folder. Never over a server: the folder must hold none, and no
//! server may have it open.

use std::{
    fs,
    path::{Path, PathBuf},
};

use rusqlite::{Connection, params};

use super::{
    backup::sync_folder,
    check::{self, Unpacked},
    sealed,
};
use crate::{
    audit,
    config::{Config, TlsMode},
    data::open::{self, RUNS_DB, SERVER_DB},
    door::error::Trouble,
    invite::Invite,
    tls,
};

/// Left in the folder while files are moved into it, so an interrupted restore can be run again.
const UNFINISHED: &str = ".restore-unfinished";
/// What a server's folder holds, in the order they are moved in. `server.db` goes last: without it
/// no server starts from a half restored folder.
const MOVED: [&str; 7] = [
    "blobs",
    "tls",
    "key",
    sealed::FILE,
    crate::config::FILE,
    RUNS_DB,
    SERVER_DB,
];

pub struct Asked {
    pub data: PathBuf,
    pub file: PathBuf,
    pub code: Option<String>,
    pub revoke_keys: bool,
    pub paused: bool,
}

#[derive(Debug)]
pub struct Restored {
    /// When the backup was made, in milliseconds since 1970.
    pub made_at: i64,
    pub invite: Invite,
    /// Set when the server got new keys: the code to keep from now on.
    pub new_code: Option<String>,
    /// The code opened no key for the certificate in the backup, so a new one was made.
    pub new_certificate: bool,
    /// The address the invite link leads to.
    pub address: String,
    /// Files `server.yaml` names that are not on this machine.
    pub missing: Vec<String>,
    /// API keys that still work, as name and owner.
    pub keys: Vec<(String, String)>,
    /// People who can sign in, as login and name.
    pub people: Vec<(String, String)>,
    /// Secrets the server itself could read, which have to be entered again.
    pub secrets: Vec<String>,
}

/// Blocking.
pub fn restore(asked: &Asked, now: i64) -> Result<Restored, Trouble> {
    let data = &asked.data;
    let existed = data.exists();
    open::private_dir(data).map_err(|error| {
        Trouble::invalid(format!("could not create {}: {error}", data.display()))
    })?;
    let done = into(asked, now);
    if done.is_err() && !existed {
        // It was made just now and holds nothing of anyone's.
        let _ = fs::remove_dir_all(data);
    }
    done
}

fn into(asked: &Asked, now: i64) -> Result<Restored, Trouble> {
    let data = &asked.data;
    let _lock = open::lock(data).map_err(|_| {
        Trouble::conflict("a server has this data folder open; stop it, then restore")
    })?;
    refuse_data(data)?;
    clear_leftovers(data)?;
    let unpacked = check::unpack(&asked.file, data)?;
    let staged = unpacked.dir.path();
    let config = Config::load(staged)?;
    let (new_code, new_certificate) = keys_of(&unpacked, &config, asked.code.as_deref())?;
    let (keys, people, secrets) = adjust(staged, asked, new_code.is_some(), now)?;
    move_in(staged, data)?;
    Ok(Restored {
        made_at: unpacked.manifest.at,
        invite: Invite::of(data, &config)?,
        new_code,
        new_certificate,
        address: config.address(),
        missing: missing(&config),
        keys,
        people,
        secrets,
    })
}

/// A backup holds nothing from outside the data folder.
fn missing(config: &Config) -> Vec<String> {
    let mail = config.mail.as_ref();
    [
        config.certificate.as_ref(),
        config.key.as_ref(),
        mail.and_then(|mail| mail.password_file.as_ref()),
        mail.and_then(|mail| mail.ca.as_ref()),
    ]
    .into_iter()
    .flatten()
    .filter(|file| !file.exists())
    .map(|file| file.display().to_string())
    .collect()
}

fn refuse_data(data: &Path) -> Result<(), Trouble> {
    let unfinished = data.join(UNFINISHED).exists();
    let taken = data.join(SERVER_DB).exists()
        || (!unfinished
            && MOVED
                .iter()
                .any(|name| data.join(name).exists() && !is_empty(&data.join(name))));
    if !taken {
        return Ok(());
    }
    let shown = data.display();
    // Under Compose the folder is a volume, which cannot be moved.
    let instead = match apivo_core::env_var("SERVER_COMPOSE") {
        Some(_) => "copy its backups out of the volume first, then delete it with: docker compose \
                    down -v"
            .into(),
        None => format!("move it away first, for example: mv \"{shown}\" \"{shown}.old\""),
    };
    Err(Trouble::conflict(&format!(
        "{shown} already holds a server's data and is never overwritten. To replace it, {instead}"
    )))
}

fn is_empty(path: &Path) -> bool {
    fs::read_dir(path).is_ok_and(|mut entries| entries.next().is_none())
}

/// Folders an interrupted run unpacked into.
fn clear_leftovers(data: &Path) -> Result<(), Trouble> {
    for entry in fs::read_dir(data)? {
        let entry = entry?;
        if entry
            .file_name()
            .to_string_lossy()
            .starts_with(".apivo-unpack-")
        {
            fs::remove_dir_all(entry.path())?;
        }
    }
    Ok(())
}

/// Puts the server's keys into the staged folder: those of the backup when the code opens them,
/// new ones otherwise. Returns the new code in the second case, and whether the certificate is new
/// although the code was right.
fn keys_of(
    unpacked: &Unpacked,
    config: &Config,
    code: Option<&str>,
) -> Result<(Option<String>, bool), Trouble> {
    let staged = unpacked.dir.path();
    let (certificate, tls_key) = tls::own_files(staged);
    if let Some(code) = code {
        let bytes = fs::read(staged.join(sealed::FILE)).map_err(|_| {
            Trouble::invalid("this backup holds no sealed keys; restore it without a recovery code")
        })?;
        let keys = sealed::read(&bytes, code)?;
        open::private_file(&staged.join("key"), &keys.key)?;
        if let Some(key) = keys.tls_key {
            open::private_dir(&staged.join("tls"))?;
            open::private_file(&tls_key, &key)?;
        }
        // Made after the recovery code, so its key was never wrapped with it.
        let stale =
            config.tls == TlsMode::SelfSigned && tls::check(&certificate, &tls_key).is_err();
        if stale {
            let _ = fs::remove_file(certificate);
            tls::ensure_own(staged)?;
            sealed::write_with(staged, code)?;
        }
        return Ok((None, stale));
    }
    let _ = fs::remove_file(certificate);
    let _ = fs::remove_file(staged.join(sealed::FILE));
    let fresh = apivo_local::Key::random().map_err(|error| Trouble::Internal(error.to_string()))?;
    open::private_file(&staged.join("key"), fresh.bytes())?;
    if config.tls == TlsMode::SelfSigned {
        tls::ensure_own(staged)?;
    }
    Ok((Some(sealed::write(staged)?), false))
}

type Lists = (Vec<(String, String)>, Vec<(String, String)>, Vec<String>);

/// What a restored server must not carry over from the day of the backup.
fn adjust(staged: &Path, asked: &Asked, new_keys: bool, now: i64) -> Result<Lists, Trouble> {
    let mut db = open::connect(&staged.join(SERVER_DB), true)?;
    let change = db.transaction()?;
    // Sessions and one-time codes: whoever was signed out since the backup stays out.
    let kept = match asked.revoke_keys {
        true => "",
        false => "key",
    };
    change.execute(
        "UPDATE credential SET revoked_at = ?1 WHERE revoked_at IS NULL AND kind <> ?2",
        params![now, kept],
    )?;
    let mut secrets = vec![];
    if new_keys {
        // Sealed with the old key, so no code from an authenticator could be checked again.
        change.execute("DELETE FROM second_factor", [])?;
        secrets = column(
            &change,
            "SELECT DISTINCT w.name || ' / ' || b.secret FROM secret_box b
             JOIN workspace w ON w.id = b.workspace WHERE b.recipient_kind = 'server' ORDER BY 1",
        )?;
        change.execute("DELETE FROM secret_box WHERE recipient_kind = 'server'", [])?;
    }
    if asked.paused {
        change.execute(
            "INSERT INTO setting (key, value, at) VALUES ('runs.paused', 'true', ?1)
             ON CONFLICT (key) DO UPDATE SET value = 'true', at = ?1",
            [now],
        )?;
    }
    audit::write(
        &change,
        now,
        &audit::Entry {
            act: "server.restore",
            place: "server",
            ..audit::Entry::default()
        },
    )?;
    let keys = pairs(
        &change,
        "SELECT c.name, a.name FROM credential c JOIN account a ON a.id = c.account
         WHERE c.kind = 'key' AND c.revoked_at IS NULL AND c.off_at IS NULL
           AND (c.expires_at IS NULL OR c.expires_at > ?1) AND a.state = 'active'
         ORDER BY a.name, c.name",
        now,
    )?;
    let people = pairs(
        &change,
        "SELECT login, name FROM account WHERE kind = 'person' AND state = 'active'
           AND (expires_at IS NULL OR expires_at > ?1) ORDER BY login",
        now,
    )?;
    change.commit()?;
    Ok((keys, people, secrets))
}

fn pairs(db: &Connection, sql: &str, now: i64) -> Result<Vec<(String, String)>, Trouble> {
    let mut query = db.prepare(sql)?;
    let rows = query.query_map([now], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn column(db: &Connection, sql: &str) -> Result<Vec<String>, Trouble> {
    let mut query = db.prepare(sql)?;
    let rows = query.query_map([], |r| r.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn move_in(staged: &Path, data: &Path) -> Result<(), Trouble> {
    open::private_file(&data.join(UNFINISHED), b"")?;
    for name in MOVED {
        let (from, to) = (staged.join(name), data.join(name));
        // Left by a run that was interrupted here.
        if to.is_dir() {
            fs::remove_dir_all(&to)?;
        } else if to.exists() {
            fs::remove_file(&to)?;
        }
        if from.exists() {
            fs::rename(from, to)?;
        }
    }
    sync_folder(data)?;
    fs::remove_file(data.join(UNFINISHED))?;
    Ok(())
}
