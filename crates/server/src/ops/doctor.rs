//! Looks for what will hurt later, and says what to do about each thing.

use apivo_wire::HealthCheck;

use super::disk::{LOW, Space};
use crate::clock::DAY;

/// What the checks look at. `None` where something could not be found out, or was not asked.
#[derive(Clone, Debug)]
pub struct Facts {
    pub writable: bool,
    /// Files or folders others on the machine can read.
    pub exposed: Vec<String>,
    pub space: Option<Space>,
    /// What `quick_check` said, when not "ok".
    pub corrupt: Option<String>,
    /// Seconds this machine's clock is off.
    pub skew: Option<i64>,
    /// Days until the certificate ends.
    pub certificate_days: Option<i64>,
    /// Whether the address in the invite link answered from this machine.
    pub reachable: Option<bool>,
    pub listens_publicly: bool,
    pub address: String,
    pub now: i64,
    pub automatic: bool,
    pub newest_backup: Option<i64>,
    pub failure: Option<String>,
    /// When the server was set up, so a new one is not nagged.
    pub since: i64,
    pub left_at: Option<i64>,
    pub remind: bool,
    pub recovery_code: bool,
    pub backups_beside_data: bool,
    /// The data's version and the one this program writes.
    pub schema: (u32, u32),
}

impl Facts {
    /// A server with nothing wrong; checks start from here in tests.
    pub fn healthy(now: i64) -> Self {
        Self {
            writable: true,
            exposed: vec![],
            space: Some(Space {
                free: 40 << 30,
                total: 100 << 30,
            }),
            corrupt: None,
            skew: None,
            certificate_days: Some(3000),
            reachable: Some(true),
            listens_publicly: false,
            address: "https://10.0.0.5:8443".into(),
            now,
            automatic: true,
            newest_backup: Some(now),
            failure: None,
            since: now - 30 * DAY,
            left_at: Some(now),
            remind: true,
            recovery_code: true,
            backups_beside_data: false,
            schema: (1, 1),
        }
    }
}

fn check(id: &str, ok: bool, good: &str, bad: String, fix: &str) -> HealthCheck {
    HealthCheck {
        id: id.into(),
        ok,
        message: if ok { good.into() } else { bad },
        fix: (!ok).then(|| fix.into()),
    }
}

pub fn checks(facts: &Facts) -> Vec<HealthCheck> {
    let now = facts.now;
    let mut found = vec![
        check(
            "data-folder",
            facts.writable,
            "the data folder can be read and written",
            "the data folder cannot be written".into(),
            "give the user that runs the server this folder, then restart it",
        ),
        check(
            "permissions",
            facts.exposed.is_empty(),
            "only the server's user can read the data",
            format!(
                "others on this machine can read {}",
                facts.exposed.join(", ")
            ),
            "run chmod 700 on the folders and chmod 600 on the files",
        ),
    ];
    if let Some(space) = facts.space {
        let enough = space.free >= LOW && space.free >= space.total / 10;
        found.push(check(
            "disk",
            enough,
            "there is room on the disk",
            match space.free < LOW {
                true => format!("only {} MB are free on the disk", space.free >> 20),
                false => format!(
                    "only {} GB are free on the disk, under a tenth of it",
                    space.free >> 30
                ),
            },
            "free some space, or move the data to a larger disk",
        ));
    }
    found.push(check(
        "database",
        facts.corrupt.is_none(),
        "the database is sound",
        format!(
            "the database is damaged: {}",
            facts.corrupt.as_deref().unwrap_or_default()
        ),
        "stop the server and restore the newest backup into an empty folder",
    ));
    if let Some(skew) = facts.skew {
        found.push(check(
            "clock",
            skew.abs() <= 30,
            "the clock is right",
            format!("this machine's clock is off by {} seconds", skew.abs()),
            "turn on time synchronisation on this machine",
        ));
    }
    if let Some(days) = facts.certificate_days {
        found.push(check(
            "certificate",
            days >= 14,
            "the certificate is good for a while",
            format!("the certificate ends in {} days", days.max(0)),
            "renew the certificate files; the server rereads them by itself",
        ));
    }
    if let Some(reachable) = facts.reachable {
        found.push(check(
            "address",
            reachable,
            "the address in the invite link answers from this machine",
            format!("{} does not answer from this machine", facts.address),
            "check address in server.yaml and the firewall; some networks do not let a machine reach its own public address",
        ));
    }
    found.push(check(
        "exposure",
        !facts.listens_publicly,
        "the server does not listen on a public address by itself",
        "the server listens on a public address, so anyone on the Internet can knock".into(),
        "if that is not wanted, set listen in server.yaml to an address of your own network",
    ));
    let recent = facts.newest_backup.is_some_and(|at| now - at <= 2 * DAY);
    found.push(check(
        "backup",
        recent && facts.failure.is_none(),
        "there is a recent backup",
        match &facts.failure {
            Some(failure) => format!("the last automatic backup failed: {failure}"),
            None if facts.automatic => "no backup was made in the last two days".into(),
            None => "automatic backups are off and there is no recent one".into(),
        },
        "run apivo-server backup and read what it says",
    ));
    let left = facts.left_at.unwrap_or(facts.since);
    found.push(check(
        "off-site",
        !facts.remind || now - left <= 7 * DAY,
        "a backup was copied away from this server lately",
        "no backup has left this server in the last seven days; if the disk dies, they die with it"
            .into(),
        "download one in the app, or copy a file from the backup folder to another machine",
    ));
    if facts.backups_beside_data {
        found.push(check(
            "backup-disk",
            !facts.remind,
            "backups are copied to another place",
            "backups are kept on the same disk as the data".into(),
            "set backup.dir in server.yaml to a folder on another disk, or download them",
        ));
    }
    found.push(check(
        "recovery-code",
        facts.recovery_code,
        "backups hold the server's keys, wrapped with the recovery code",
        "this server has no recovery code, so its backups hold no keys".into(),
        "run apivo-server recovery-code and write the code down",
    ));
    let (data, program) = facts.schema;
    found.push(check(
        "version",
        data == program,
        "the data matches this version",
        format!("the data is at version {data} and this apivo-server writes version {program}"),
        "run the newest apivo-server; it upgrades the data when it starts",
    ));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_798_632_000_000;

    fn failing(change: impl Fn(&mut Facts)) -> Vec<String> {
        let mut facts = Facts::healthy(NOW);
        change(&mut facts);
        let found = checks(&facts);
        let bad: Vec<String> = found
            .iter()
            .filter(|one| !one.ok)
            .map(|one| one.id.clone())
            .collect();
        assert!(found.iter().all(|one| one.ok == one.fix.is_none()));
        bad
    }

    #[test]
    fn a_healthy_server_has_nothing_to_report() {
        assert_eq!(failing(|_| {}), Vec::<String>::new());
    }

    #[test]
    fn each_thing_that_goes_wrong_is_named() {
        type Change = fn(&mut Facts);
        let cases: [(&str, Change); 17] = [
            ("data-folder", |f| f.writable = false),
            ("permissions", |f| f.exposed = vec!["server.db".into()]),
            ("disk", |f| {
                f.space = Some(Space {
                    free: 1 << 30,
                    total: 10 << 30,
                })
            }),
            // Over 2 GB, yet under a tenth of a large disk.
            ("disk", |f| {
                f.space = Some(Space {
                    free: 5 << 30,
                    total: 100 << 30,
                })
            }),
            ("database", |f| f.corrupt = Some("row 7 missing".into())),
            ("clock", |f| f.skew = Some(-95)),
            ("certificate", |f| f.certificate_days = Some(13)),
            ("address", |f| f.reachable = Some(false)),
            ("exposure", |f| f.listens_publicly = true),
            ("backup", |f| f.newest_backup = None),
            ("backup", |f| f.newest_backup = Some(f.now - 3 * DAY)),
            ("backup", |f| f.failure = Some("a file is missing".into())),
            ("off-site", |f| f.left_at = None),
            ("off-site", |f| f.left_at = Some(f.now - 8 * DAY)),
            ("backup-disk", |f| f.backups_beside_data = true),
            ("recovery-code", |f| f.recovery_code = false),
            ("version", |f| f.schema = (1, 2)),
        ];
        for (id, change) in cases {
            assert_eq!(failing(change), [id]);
        }
    }

    #[test]
    fn a_new_server_and_one_whose_owner_copies_elsewhere_are_not_nagged() {
        let new = failing(|f| {
            f.left_at = None;
            f.since = f.now - DAY;
        });
        assert!(new.is_empty(), "{new:?}");
        let other_way = failing(|f| {
            f.left_at = None;
            f.remind = false;
            f.backups_beside_data = true;
        });
        assert!(other_way.is_empty(), "{other_way:?}");
    }
}
