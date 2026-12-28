#![allow(dead_code, clippy::too_many_arguments)]

use rusqlite::{Connection, params};
use s1post_access::{Access, Act, Denied, On, need};

pub const NOW: i64 = 100;

/// The server's own schema, so a column name that drifts turns the test red.
const SCHEMA: &str = include_str!("../../../server/src/data/schema/1.sql");

pub fn empty() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    exec(&db, "PRAGMA foreign_keys = OFF");
    exec(&db, SCHEMA);
    db
}

pub fn exec(db: &Connection, sql: &str) {
    db.execute_batch(sql)
        .unwrap_or_else(|e| panic!("{e}: {sql}"));
}

pub fn team(db: &Connection, id: &str, org: Option<&str>, state: &str, policy: &str) {
    db.execute(
        "INSERT INTO team (id, org, name, state, policy) VALUES (?1, ?2, ?1, ?3, ?4)",
        params![id, org, state, policy],
    )
    .unwrap();
}

pub fn account(db: &Connection, id: &str, kind: &str) {
    db.execute(
        "INSERT INTO account (id, kind, name, created_at) VALUES (?1, ?2, ?1, 0)",
        params![id, kind],
    )
    .unwrap();
}

pub fn workspace(
    db: &Connection,
    id: &str,
    team: &str,
    kind: &str,
    audience: &str,
    team_role: &str,
) {
    db.execute(
        "INSERT INTO workspace (id, team, owner, name, kind, audience, team_role, created_at)
         VALUES (?1, ?2, 'an', ?1, ?3, ?4, ?5, 0)",
        params![id, team, kind, audience, team_role],
    )
    .unwrap();
}

pub fn grant(
    db: &Connection,
    holder: &str,
    scope: &str,
    place: &str,
    root: &str,
    role: &str,
    party: Option<&str>,
    until: Option<i64>,
) {
    db.execute(
        "INSERT OR IGNORE INTO role_grant (holder, scope, place, root, role, party, owner, at, expires_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'an', 0, ?7)",
        params![holder, scope, place, root, role, party, until],
    )
    .unwrap();
}

/// A test key's token is its ID.
pub fn key(db: &Connection, id: &str, account: &str, limits: &str, until: Option<i64>) {
    db.execute(
        "INSERT INTO credential (id, account, kind, name, owner, hash, hint, limits, created_at, expires_at)
         VALUES (?1, ?2, 'key', ?1, ?2, CAST(?1 AS BLOB), '', ?3, 0, ?4)",
        params![id, account, limits, until],
    )
    .unwrap();
}

pub fn item(db: &Connection, ws: &str, id: &str, kind: &str, parent: Option<&str>, root: &str) {
    db.execute(
        "INSERT INTO item (workspace, id, team, owner, kind, root, parent, position, blob, content_rev,
                           place_rev, seq, deleted, changed_by, changed_at)
         VALUES (?1, ?2, 't1', 'an', ?3, ?4, ?5, 0, '', 1, 1,
                 (SELECT ifnull(max(seq), 0) + 1 FROM item), 0, 'an', 0)",
        params![ws, id, kind, root, parent],
    )
    .unwrap();
}

/// A small company with every kind of person, workspace and rule.
pub fn world() -> Connection {
    let db = empty();
    exec(&db, "INSERT INTO org VALUES ('o1', 'Company')");
    for (id, org, state, policy) in [
        ("t1", Some("o1"), "open", "{}"),
        ("t2", Some("o1"), "open", "{}"),
        ("t3", None, "open", "{}"),
        ("t4", None, "frozen", "{}"),
        (
            "t5",
            None,
            "open",
            r#"{"blockExport":true,"blockGuests":true}"#,
        ),
        ("t6", None, "open", "not json"),
    ] {
        team(&db, id, org, state, policy);
    }
    exec(
        &db,
        "INSERT INTO crowd VALUES ('g-qa', 't1', 'QA'), ('g-dev', 't1', 'Dev')",
    );
    for (id, team, kind, audience, team_role) in [
        ("shared", "t1", "internal", "team", "viewer"),
        ("private", "t1", "internal", "invited", "viewer"),
        ("partners", "t1", "partner", "team", "viewer"),
        ("public", "t1", "public", "invited", "viewer"),
        ("second", "t2", "internal", "team", "editor"),
        ("frozen", "t4", "internal", "team", "editor"),
        ("strict", "t5", "internal", "team", "editor"),
        ("broken", "t6", "internal", "team", "editor"),
    ] {
        workspace(&db, id, team, kind, audience, team_role);
    }
    for id in [
        "an", "binh", "chi", "dung", "em", "giang", "hoa", "guest", "dt1", "dt2", "dt3", "lead",
        "sec", "pm", "cm", "tm", "om", "removed", "locked", "multi", "bill", "expired", "net",
        "flow",
    ] {
        account(&db, id, "person");
        key(&db, id, id, "{}", None);
    }
    account(&db, "ci", "service");
    account(&db, "robot", "robot");
    account(&db, "link", "link");
    exec(
        &db,
        "UPDATE account SET state = 'removed' WHERE id = 'removed';
               UPDATE account SET state = 'locked' WHERE id = 'locked'",
    );
    for (ws, id, kind, parent, root) in [
        ("shared", "c1", "collection", None, "c1"),
        ("shared", "f1", "folder", Some("c1"), "c1"),
        ("shared", "r1", "request", Some("f1"), "c1"),
        ("shared", "c2", "collection", None, "c2"),
        ("shared", "r2", "request", Some("c2"), "c2"),
        ("shared", "e1", "environment", None, "e1"),
        ("shared", "m1", "mock", None, "m1"),
        ("shared", "mon1", "monitor", None, "mon1"),
        ("shared", "s1", "spec", None, "s1"),
        ("shared", "fl1", "flow", None, "fl1"),
        ("shared", "team-key", "secret", None, "team-key"),
        ("shared", "em-key", "secret", None, "em-key"),
        ("private", "c1", "collection", None, "c1"),
        ("private", "r1", "request", Some("c1"), "c1"),
        ("private", "c9", "collection", None, "c9"),
        ("partners", "p1", "collection", None, "p1"),
        ("public", "x1", "collection", None, "x1"),
        ("public", "xs", "secret", None, "xs"),
        ("second", "k1", "collection", None, "k1"),
        ("frozen", "l1", "collection", None, "l1"),
        ("strict", "h1", "collection", None, "h1"),
        ("broken", "z1", "collection", None, "z1"),
        ("private", "nf", "networkFolder", None, "nf"),
    ] {
        item(&db, ws, id, kind, parent, root);
    }
    let g = |holder: &str, scope: &str, place: &str, root: &str, role: &str| {
        grant(&db, holder, scope, place, root, role, None, None);
    };
    g("an", "server", "", "", "superAdmin");
    g("binh", "team", "t1", "", "admin");
    for h in [
        "chi", "dung", "em", "giang", "hoa", "sec", "pm", "cm", "bill", "removed", "locked",
        "expired",
    ] {
        g(h, "team", "t1", "", "developer");
    }
    g("chi", "workspace", "shared", "", "editor");
    g("dung", "workspace", "shared", "", "admin");
    g("giang", "root", "shared", "c1", "editor");
    exec(
        &db,
        "INSERT INTO crowd_member VALUES ('g-qa', 'hoa', 1), ('g-qa', 'multi', 0), ('g-dev', 'multi', 0)",
    );
    g("g-qa", "root", "shared", "m1", "editor");
    g("g-dev", "root", "shared", "mon1", "editor");
    g("multi", "team", "t1", "", "developer");
    g("guest", "team", "t1", "", "guest");
    g("guest", "root", "shared", "c1", "guestViewer");
    for (holder, role, party) in [
        ("dt1", "partnerEditor", "acme"),
        ("dt2", "partnerViewer", "acme"),
        ("dt3", "partnerViewer", "beta"),
        ("lead", "partnerLead", "acme"),
    ] {
        grant(
            &db,
            holder,
            "workspace",
            "partners",
            "",
            role,
            Some(party),
            None,
        );
    }
    grant(&db, "dt1", "team", "t1", "", "partner", Some("acme"), None);
    g("sec", "team", "t1", "", "securityManager");
    g("pm", "team", "t1", "", "partnerManager");
    g("cm", "team", "t1", "", "communityManager");
    g("tm", "team", "t2", "", "teamManager");
    g("om", "org", "o1", "", "orgManager");
    g("bill", "team", "t1", "", "billing");
    g("em", "root", "shared", "em-key", "secretOwner");
    g("hoa", "root", "shared", "team-key", "secretUser");
    g("net", "root", "private", "nf", "folderManager");
    g("flow", "root", "shared", "fl1", "runner");
    g("ci", "workspace", "shared", "", "editor");
    g("robot", "root", "shared", "c1", "robot");
    g("robot", "root", "shared", "e1", "robot");
    g("link", "root", "shared", "c1", "link");
    grant(
        &db,
        "expired",
        "workspace",
        "private",
        "",
        "editor",
        None,
        Some(50),
    );
    for (h, t) in [("chi", "t4"), ("dung", "t5"), ("giang", "t6")] {
        g(h, "team", t, "", "developer");
    }
    g("guest", "root", "strict", "h1", "guestViewer");
    g("chi", "root", "strict", "h1", "future-role");
    let read_c1 = r#"{"acts":"read","workspace":"shared","root":"c1"}"#;
    key(&db, "k-ci", "ci", "{}", None);
    key(&db, "k-ci-read", "ci", r#"{"acts":"read"}"#, None);
    key(&db, "k-robot", "robot", "{}", None);
    key(&db, "k-link", "link", read_c1, None);
    key(&db, "k-an-c1", "an", read_c1, None);
    key(&db, "k-expired", "chi", "{}", Some(50));
    key(&db, "k-unknown", "chi", r#"{"acts":"new-act"}"#, None);
    key(&db, "k-junk", "chi", "{{", None);
    key(&db, "k-run", "chi", r#"{"acts":"run"}"#, None);
    db
}

/// The answer as the caller sees it. An empty key is someone who has not signed in.
pub fn ask(db: &Connection, key: &str, act: Act, on: On) -> &'static str {
    let access = Access { db, now: NOW };
    let who = if key.is_empty() {
        s1post_access::Caller::stranger()
    } else {
        match access.identify(key.as_bytes()) {
            Ok(who) => who,
            Err(_) => return "401",
        }
    };
    macro_rules! one {
        ($($name:ident),*) => {
            match act {
                $(Act::$name => answer(access.check::<need::$name>(&who, on).map(drop)),)*
                other => panic!("no case yet for {other:?}"),
            }
        };
    }
    one!(
        See,
        Read,
        Run,
        Export,
        Edit,
        Create,
        Remove,
        Deploy,
        Settings,
        Members,
        UseSecret,
        RevealSecret,
        TeamMembers,
        Keys,
        Billing,
        Groups,
        ApprovePublic,
        Catalog,
        ServerSettings,
        Backup
    )
}

fn answer(result: Result<(), Denied>) -> &'static str {
    match result {
        Ok(()) => "ok",
        Err(Denied::Unknown) => "401",
        Err(Denied::Hidden) => "404",
        Err(Denied::Forbidden) => "403",
        Err(Denied::Broken(_)) => "500",
    }
}
