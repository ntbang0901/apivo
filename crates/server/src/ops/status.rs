//! Gathers how the server is doing, for the command line beside a running server and for the app.

use std::{
    fs,
    net::{IpAddr, TcpStream, ToSocketAddrs},
    path::Path,
    time::Duration,
};

use apivo_wire::{BackupFile, BackupState, ServerProblem, ServerStatus};
use openssl::{asn1::Asn1Time, x509::X509};
use rusqlite::{Connection, OpenFlags, OptionalExtension};

use super::{
    disk::{self, Disk},
    doctor::{self, Facts},
    heartbeat::Heartbeat,
    kept::Shelf,
    record::{self, Record},
    sealed,
};
use crate::{
    config::{Config, TlsMode},
    data::open::{self, SERVER_DB, SERVER_STEPS},
    door::error::Trouble,
    tls,
};

pub const REMIND: &str = "backup.remind";

pub struct Look<'a> {
    pub data: &'a Path,
    pub config: &'a Config,
    pub now: i64,
    pub disk: &'a Disk,
    /// From the running server, or from the file it writes. `None` when none is running.
    pub beat: Option<Heartbeat>,
    /// What an earlier look found wrong with the database, when it is recent enough to reuse.
    pub checked: Option<Option<String>>,
}

fn reading(data: &Path) -> Result<Connection, Trouble> {
    let db = Connection::open_with_flags(data.join(SERVER_DB), OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    db.busy_timeout(Duration::from_secs(5))?;
    db.pragma_update(None, "query_only", true)?;
    Ok(db)
}

/// What can be known without reaching out of the machine. Blocking.
pub fn facts(look: &Look) -> Result<Facts, Trouble> {
    let (data, config, now) = (look.data, look.config, look.now);
    let db = reading(data)?;
    let record = Record::read(data);
    let corrupt = match &look.checked {
        Some(found) => found.clone(),
        None => {
            let said = db.query_row("PRAGMA quick_check(1)", [], |r| r.get(0));
            let said: String = said.unwrap_or_else(|error| error.to_string());
            (said != "ok").then_some(said)
        }
    };
    let is_corrupt = corrupt.is_some();
    let shelf = shelf(look, is_corrupt)?;
    let since = db.query_row(
        "SELECT ifnull(min(created_at), ?1) FROM account",
        [now],
        |r| r.get(0),
    );
    Ok(Facts {
        data: data.to_owned(),
        writable: can_write(data),
        exposed: exposed(data),
        space: look.disk.space(data),
        corrupt,
        skew: None,
        certificate_days: certificate_days(data, config),
        reachable: None,
        listens_publicly: is_public(config.listen.ip()),
        address: config.address(),
        now,
        automatic: config.backup.enabled,
        newest_backup: shelf.newest(now).map(|one| one.at),
        failure: record.failure.map(|failure| failure.message),
        since: spared(since, is_corrupt, now)?,
        left_at: record::left_at(data),
        remind: spared(reminds(&db), is_corrupt, true)?,
        recovery_code: data.join(sealed::FILE).exists(),
        backups_beside_data: same_disk(data, &shelf.folder),
        schema: (
            db.pragma_query_value(None, "user_version", |r| r.get(0))?,
            SERVER_STEPS.len() as u32,
        ),
    })
}

/// Everything `status` shows, with the checks `facts` leads to. Blocking.
pub fn gather(look: &Look, facts: &Facts) -> Result<ServerStatus, Trouble> {
    let (data, config) = (look.data, look.config);
    let db = reading(data)?;
    let is_corrupt = facts.corrupt.is_some();
    let count = |sql: &str| spared(db.query_row(sql, [], |r| r.get::<_, i64>(0)), is_corrupt, 0);
    let shelf = shelf(look, is_corrupt)?;
    let record = Record::read(data);
    let files: Vec<BackupFile> = shelf
        .list()
        .into_iter()
        .map(|one| BackupFile {
            sound: record.tried.get(&one.name).map(|tried| tried.sound),
            at: one.at,
            bytes: one.bytes as i64,
            name: one.name,
        })
        .collect();
    let data_bytes: u64 = [
        SERVER_DB,
        "server.db-wal",
        open::RUNS_DB,
        "runs.db-wal",
        "blobs",
    ]
    .iter()
    .map(|name| disk::size_of(&data.join(name)))
    .sum();
    let space = facts.space;
    let beat = look.beat.as_ref();
    Ok(ServerStatus {
        version: beat.map_or_else(
            || env!("CARGO_PKG_VERSION").into(),
            |beat| beat.version.clone(),
        ),
        running_for: beat.map(|beat| (look.now - beat.started_at).max(0)),
        address: config.address(),
        memory: beat.and_then(|beat| beat.memory).map(|bytes| bytes as i64),
        disk_free: space.map(|space| space.free as i64),
        disk_total: space.map(|space| space.total as i64),
        data_bytes: data_bytes as i64,
        people: count("SELECT count(*) FROM account WHERE kind = 'person' AND state = 'active'")?,
        workspaces: count("SELECT count(*) FROM workspace WHERE removed_at IS NULL")?,
        backups: BackupState {
            automatic: config.backup.enabled,
            folder: shelf.folder.display().to_string(),
            bytes: files.iter().map(|one| one.bytes).sum(),
            files,
            failure: record.failure.map(|failure| ServerProblem {
                at: failure.at,
                message: failure.message,
                request: None,
            }),
            left_at: facts.left_at,
            remind: facts.remind,
        },
        errors: beat.map_or_else(Vec::new, |beat| beat.errors.clone()),
        checks: doctor::checks(facts),
    })
}

/// What was read, or `instead` when the damage already found kept it from being read: then the
/// checks have to be seen more than ever.
fn spared<T, E: Into<Trouble>>(
    found: Result<T, E>,
    is_corrupt: bool,
    instead: T,
) -> Result<T, Trouble> {
    match found {
        Err(_) if is_corrupt => Ok(instead),
        found => found.map_err(Into::into),
    }
}

fn shelf(look: &Look, is_corrupt: bool) -> Result<Shelf, Trouble> {
    let whole = Shelf::whole(look.config.backups_in(look.data));
    spared(Shelf::of(look.data, look.config), is_corrupt, whole)
}

pub fn reminds(db: &Connection) -> Result<bool, Trouble> {
    let said: Option<String> = db
        .query_row("SELECT value FROM setting WHERE key = ?1", [REMIND], |r| {
            r.get(0)
        })
        .optional()?;
    Ok(said.as_deref() != Some("false"))
}

fn can_write(data: &Path) -> bool {
    tempfile::Builder::new()
        .prefix(".probe-")
        .tempfile_in(data)
        .is_ok()
}

#[cfg(unix)]
fn exposed(data: &Path) -> Vec<String> {
    use std::os::unix::fs::PermissionsExt;
    let names = [
        "",
        "key",
        "key.sealed",
        SERVER_DB,
        "tls/key.pem",
        "backups",
        "blobs",
    ];
    names
        .iter()
        .filter(|name| {
            fs::metadata(data.join(name)).is_ok_and(|found| {
                // The databases sit in a folder only its owner can enter.
                let inside = **name == SERVER_DB || **name == "blobs";
                !inside && found.permissions().mode() & 0o077 != 0
            })
        })
        .map(|name| match name.is_empty() {
            true => "the data folder".to_owned(),
            false => (*name).to_owned(),
        })
        .collect()
}

#[cfg(not(unix))]
fn exposed(_: &Path) -> Vec<String> {
    vec![]
}

#[cfg(unix)]
fn same_disk(data: &Path, folder: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    // A folder not made yet will be made where its parent is.
    let found = folder.ancestors().find_map(|one| fs::metadata(one).ok());
    let data = fs::metadata(data);
    matches!((data, found), (Ok(data), Some(folder)) if data.dev() == folder.dev())
}

#[cfg(not(unix))]
fn same_disk(_: &Path, _: &Path) -> bool {
    false
}

fn certificate_days(data: &Path, config: &Config) -> Option<i64> {
    let path = match config.tls {
        TlsMode::Proxy => return None,
        TlsMode::Files => config.certificate.clone()?,
        TlsMode::SelfSigned => tls::own_files(data).0,
    };
    let certificate = X509::from_pem(&fs::read(path).ok()?).ok()?;
    let today = Asn1Time::days_from_now(0).ok()?;
    Some(i64::from(today.diff(certificate.not_after()).ok()?.days))
}

/// Listening on every address is what a container does; only an address that is itself public is
/// reported.
fn is_public(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(ip) => {
            // Carrier-grade NAT, also used by private networks such as Tailscale.
            let shared = ip.octets()[0] == 100 && (64..128).contains(&ip.octets()[1]);
            let inside = ip.is_loopback() || ip.is_private() || ip.is_link_local();
            !(inside || shared || ip.is_unspecified())
        }
        IpAddr::V6(ip) => {
            !(ip.is_loopback()
                || ip.is_unspecified()
                || ip.is_unique_local()
                || ip.is_unicast_link_local())
        }
    }
}

/// Whether anything answers at the address in the link.
pub fn reaches(address: &str) -> bool {
    let Ok(url) = url::Url::parse(address) else {
        return false;
    };
    let Some(host) = url.host_str() else {
        return false;
    };
    let host = host.trim_matches(['[', ']']);
    let port = url.port_or_known_default().unwrap_or(443);
    (host, port).to_socket_addrs().is_ok_and(|mut found| {
        found.any(|one| TcpStream::connect_timeout(&one, Duration::from_secs(3)).is_ok())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_address_of_its_own_on_the_internet_is_public() {
        for inside in [
            "127.0.0.1",
            "0.0.0.0",
            "::",
            "192.168.1.5",
            "10.0.0.2",
            "100.101.2.3",
            "fd00::1",
            "::1",
        ] {
            assert!(!is_public(inside.parse().unwrap()), "{inside}");
        }
        for outside in ["203.0.113.5", "8.8.8.8", "2001:db8::1", "100.200.0.1"] {
            assert!(is_public(outside.parse().unwrap()), "{outside}");
        }
    }
}
