#![allow(dead_code, clippy::too_many_arguments)]

use rusqlite::{Connection, params};
use s1post_access::{Access, Act, Denied, On, need};

pub const NOW: i64 = 100;

/// Đúng bảng của server, để tên cột lệch là test đỏ.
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

/// Token của khóa thử chính là ID của nó.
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

/// Một công ty nhỏ có đủ mọi loại người, loại workspace và quy định.
pub fn world() -> Connection {
    let db = empty();
    exec(&db, "INSERT INTO org VALUES ('o1', 'Công ty')");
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
        ("t6", None, "open", "khong phai json"),
    ] {
        team(&db, id, org, state, policy);
    }
    exec(
        &db,
        "INSERT INTO crowd VALUES ('g-qa', 't1', 'QA'), ('g-dev', 't1', 'Dev')",
    );
    for (id, team, kind, audience, team_role) in [
        ("chung", "t1", "internal", "team", "viewer"),
        ("kin", "t1", "internal", "invited", "viewer"),
        ("doitac", "t1", "partner", "team", "viewer"),
        ("mo", "t1", "public", "invited", "viewer"),
        ("kho", "t2", "internal", "team", "editor"),
        ("lanh", "t4", "internal", "team", "editor"),
        ("chat", "t5", "internal", "team", "editor"),
        ("hong", "t6", "internal", "team", "editor"),
    ] {
        workspace(&db, id, team, kind, audience, team_role);
    }
    for id in [
        "an", "binh", "chi", "dung", "em", "giang", "hoa", "khach", "dt1", "dt2", "dt3", "lead",
        "sec", "pm", "cm", "tm", "om", "nghi", "khoa", "nhieu", "bill", "het", "net", "flow",
    ] {
        account(&db, id, "person");
        key(&db, id, id, "{}", None);
    }
    account(&db, "ci", "service");
    account(&db, "robot", "robot");
    account(&db, "link", "link");
    exec(
        &db,
        "UPDATE account SET state = 'removed' WHERE id = 'nghi';
               UPDATE account SET state = 'locked' WHERE id = 'khoa'",
    );
    for (ws, id, kind, parent, root) in [
        ("chung", "c1", "collection", None, "c1"),
        ("chung", "f1", "folder", Some("c1"), "c1"),
        ("chung", "r1", "request", Some("f1"), "c1"),
        ("chung", "c2", "collection", None, "c2"),
        ("chung", "r2", "request", Some("c2"), "c2"),
        ("chung", "e1", "environment", None, "e1"),
        ("chung", "m1", "mock", None, "m1"),
        ("chung", "mon1", "monitor", None, "mon1"),
        ("chung", "s1", "spec", None, "s1"),
        ("chung", "fl1", "flow", None, "fl1"),
        ("chung", "bi-mat", "secret", None, "bi-mat"),
        ("chung", "rieng-em", "secret", None, "rieng-em"),
        ("kin", "c1", "collection", None, "c1"),
        ("kin", "r1", "request", Some("c1"), "c1"),
        ("kin", "c9", "collection", None, "c9"),
        ("doitac", "p1", "collection", None, "p1"),
        ("mo", "x1", "collection", None, "x1"),
        ("mo", "xs", "secret", None, "xs"),
        ("kho", "k1", "collection", None, "k1"),
        ("lanh", "l1", "collection", None, "l1"),
        ("chat", "h1", "collection", None, "h1"),
        ("hong", "z1", "collection", None, "z1"),
        ("kin", "nf", "networkFolder", None, "nf"),
    ] {
        item(&db, ws, id, kind, parent, root);
    }
    let g = |holder: &str, scope: &str, place: &str, root: &str, role: &str| {
        grant(&db, holder, scope, place, root, role, None, None);
    };
    g("an", "server", "", "", "superAdmin");
    g("binh", "team", "t1", "", "admin");
    for h in [
        "chi", "dung", "em", "giang", "hoa", "sec", "pm", "cm", "bill", "nghi", "khoa", "het",
    ] {
        g(h, "team", "t1", "", "developer");
    }
    g("chi", "workspace", "chung", "", "editor");
    g("dung", "workspace", "chung", "", "admin");
    g("giang", "root", "chung", "c1", "editor");
    exec(
        &db,
        "INSERT INTO crowd_member VALUES ('g-qa', 'hoa', 1), ('g-qa', 'nhieu', 0), ('g-dev', 'nhieu', 0)",
    );
    g("g-qa", "root", "chung", "m1", "editor");
    g("g-dev", "root", "chung", "mon1", "editor");
    g("nhieu", "team", "t1", "", "developer");
    g("khach", "team", "t1", "", "guest");
    g("khach", "root", "chung", "c1", "guestViewer");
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
            "doitac",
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
    g("em", "root", "chung", "rieng-em", "secretOwner");
    g("hoa", "root", "chung", "bi-mat", "secretUser");
    g("net", "root", "kin", "nf", "folderManager");
    g("flow", "root", "chung", "fl1", "runner");
    g("ci", "workspace", "chung", "", "editor");
    g("robot", "root", "chung", "c1", "robot");
    g("robot", "root", "chung", "e1", "robot");
    g("link", "root", "chung", "c1", "link");
    grant(&db, "het", "workspace", "kin", "", "editor", None, Some(50));
    for (h, t) in [("chi", "t4"), ("dung", "t5"), ("giang", "t6")] {
        g(h, "team", t, "", "developer");
    }
    g("khach", "root", "chat", "h1", "guestViewer");
    g("chi", "root", "chat", "h1", "tương-lai");
    let read_c1 = r#"{"acts":"read","workspace":"chung","root":"c1"}"#;
    key(&db, "k-ci", "ci", "{}", None);
    key(&db, "k-ci-doc", "ci", r#"{"acts":"read"}"#, None);
    key(&db, "k-robot", "robot", "{}", None);
    key(&db, "k-link", "link", read_c1, None);
    key(&db, "k-an-c1", "an", read_c1, None);
    key(&db, "k-het", "chi", "{}", Some(50));
    key(&db, "k-la", "chi", r#"{"acts":"viec-moi"}"#, None);
    key(&db, "k-rac", "chi", "{{", None);
    key(&db, "k-chay", "chi", r#"{"acts":"run"}"#, None);
    db
}

/// Câu trả lời như người gọi thấy. Khóa trống là người chưa đăng nhập.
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
                other => panic!("chưa có ca cho {other:?}"),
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
        Ok(()) => "được",
        Err(Denied::Unknown) => "401",
        Err(Denied::Hidden) => "404",
        Err(Denied::Forbidden) => "403",
        Err(Denied::Broken(_)) => "500",
    }
}
