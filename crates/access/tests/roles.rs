mod common;

use common::{NOW, ask, exec, grant, key, world};
use s1post_access::{Access, Act, Gift, On};

fn check(cases: &[(&str, &str, Act, On, &str)]) {
    let db = world();
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|&(what, key, act, on, want)| {
            let got = ask(&db, key, act, on);
            (got != want).then(|| format!("{what}: {got}, want {want}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Roles on a workspace.
#[test]
fn roles_on_a_workspace() {
    check(&[
        (
            "a Developer views a request in a team-wide workspace",
            "em",
            Act::Read,
            On::Item("shared", "r1"),
            "ok",
        ),
        (
            "a Developer edits that request",
            "em",
            Act::Edit,
            On::Item("shared", "r1"),
            "403",
        ),
        (
            "an Editor edits",
            "chi",
            Act::Edit,
            On::Item("shared", "r1"),
            "ok",
        ),
        (
            "an Editor changes workspace settings",
            "chi",
            Act::Settings,
            On::Workspace("shared"),
            "403",
        ),
        (
            "a Workspace Admin adds people",
            "dung",
            Act::Members,
            On::Workspace("shared"),
            "ok",
        ),
        (
            "a Developer views a private workspace of the same team",
            "em",
            Act::Read,
            On::Item("private", "c1"),
            "404",
        ),
        (
            "an ID that does not exist",
            "em",
            Act::Read,
            On::Item("private", "missing"),
            "404",
        ),
        (
            "someone from another team",
            "tm",
            Act::Read,
            On::Item("shared", "r1"),
            "404",
        ),
    ]);
}

/// Roles on single items.
#[test]
fn roles_on_single_items() {
    check(&[
        (
            "a Viewer with their own Editor role on c1 edits a request deep inside c1",
            "giang",
            Act::Edit,
            On::Item("shared", "r1"),
            "ok",
        ),
        (
            "that person edits the collection next to it",
            "giang",
            Act::Edit,
            On::Item("shared", "c2"),
            "403",
        ),
        (
            "that person creates a new collection in the workspace",
            "giang",
            Act::Create,
            On::Workspace("shared"),
            "403",
        ),
        (
            "an Editor of c1 in the shared workspace opens the c1 with the same ID in the private \
                one",
            "giang",
            Act::Read,
            On::Item("private", "c1"),
            "404",
        ),
        (
            "through a group: edit a mock",
            "multi",
            Act::Edit,
            On::Item("shared", "m1"),
            "ok",
        ),
        (
            "through a second group: pause a monitor",
            "multi",
            Act::Edit,
            On::Item("shared", "mon1"),
            "ok",
        ),
        (
            "through a group: a spec that was not granted",
            "multi",
            Act::Edit,
            On::Item("shared", "s1"),
            "403",
        ),
        (
            "a Group manager edits their group's members",
            "hoa",
            Act::Groups,
            On::Crowd("g-qa"),
            "ok",
        ),
        (
            "a Group manager edits another group",
            "hoa",
            Act::Groups,
            On::Crowd("g-dev"),
            "403",
        ),
        (
            "a Runner of a flow can run it",
            "flow",
            Act::Run,
            On::Item("shared", "fl1"),
            "ok",
        ),
        (
            "a Runner of a flow cannot read its content",
            "flow",
            Act::Read,
            On::Item("shared", "fl1"),
            "403",
        ),
        (
            "managing one folder of a separate catalog",
            "net",
            Act::Catalog,
            On::Item("private", "nf"),
            "ok",
        ),
        (
            "that person on the rest of the workspace",
            "net",
            Act::Read,
            On::Item("private", "c9"),
            "404",
        ),
    ]);
}

/// Administration.
#[test]
fn administration() {
    check(&[
        (
            "a Super Admin reads a private workspace",
            "an",
            Act::Read,
            On::Item("private", "c1"),
            "ok",
        ),
        (
            "a team Admin adds a member",
            "binh",
            Act::TeamMembers,
            On::Team("t1"),
            "ok",
        ),
        (
            "a team Admin reads a private workspace",
            "binh",
            Act::Read,
            On::Item("private", "c1"),
            "404",
        ),
        (
            "a team Admin hands over a private workspace when its owner leaves",
            "binh",
            Act::Members,
            On::Workspace("private"),
            "ok",
        ),
        (
            "an Admin of one team on another team",
            "binh",
            Act::TeamMembers,
            On::Team("t2"),
            "404",
        ),
        (
            "an Organization Manager reads a workspace of a team in the organization",
            "om",
            Act::Edit,
            On::Item("private", "c1"),
            "ok",
        ),
        (
            "an Organization Manager on a team outside the organization",
            "om",
            Act::TeamMembers,
            On::Team("t3"),
            "404",
        ),
        (
            "an Organization Manager changes server settings",
            "om",
            Act::ServerSettings,
            On::Server,
            "404",
        ),
        (
            "the t2 Team Manager edits the second team's collection",
            "tm",
            Act::Edit,
            On::Item("second", "k1"),
            "ok",
        ),
        (
            "Billing views invoices",
            "bill",
            Act::Billing,
            On::Team("t1"),
            "ok",
        ),
        (
            "Billing adds a member",
            "bill",
            Act::TeamMembers,
            On::Team("t1"),
            "403",
        ),
        (
            "a Community Manager approves a public workspace",
            "cm",
            Act::ApprovePublic,
            On::Workspace("public"),
            "ok",
        ),
        (
            "a Community Manager edits a private workspace",
            "cm",
            Act::Edit,
            On::Item("private", "c1"),
            "404",
        ),
    ]);
}

/// Secret.
#[test]
fn secrets() {
    check(&[
        (
            "a Workspace Editor reads the value of a shared secret",
            "chi",
            Act::RevealSecret,
            On::Item("shared", "team-key"),
            "403",
        ),
        (
            "someone it is shared with: use",
            "hoa",
            Act::UseSecret,
            On::Item("shared", "team-key"),
            "ok",
        ),
        (
            "someone it is shared with: reveal the value",
            "hoa",
            Act::RevealSecret,
            On::Item("shared", "team-key"),
            "403",
        ),
        (
            "a Security Manager reveals the value",
            "sec",
            Act::RevealSecret,
            On::Item("shared", "team-key"),
            "ok",
        ),
        (
            "the owner of a personal secret",
            "em",
            Act::RevealSecret,
            On::Item("shared", "em-key"),
            "ok",
        ),
        (
            "a public workspace does not include secrets",
            "",
            Act::UseSecret,
            On::Item("public", "xs"),
            "403",
        ),
    ]);
}

/// Guests, partners, strangers.
#[test]
fn guests_partners_and_strangers() {
    check(&[
        (
            "a Guest views the collection they were invited to",
            "guest",
            Act::Read,
            On::Item("shared", "r1"),
            "ok",
        ),
        (
            "a Guest views the collection next to it",
            "guest",
            Act::Read,
            On::Item("shared", "r2"),
            "404",
        ),
        (
            "a Guest views the workspace (name, members)",
            "guest",
            Act::See,
            On::Workspace("shared"),
            "404",
        ),
        (
            "a Guest edits",
            "guest",
            Act::Edit,
            On::Item("shared", "r1"),
            "403",
        ),
        (
            "a Guest in a team that blocks guests",
            "guest",
            Act::Read,
            On::Item("strict", "h1"),
            "404",
        ),
        (
            "a Partner Editor edits",
            "dt1",
            Act::Edit,
            On::Item("partners", "p1"),
            "ok",
        ),
        (
            "a Partner Editor deploys a monitor to the server",
            "dt1",
            Act::Deploy,
            On::Item("partners", "p1"),
            "403",
        ),
        (
            "a Partner views another team workspace even though the team is open",
            "dt1",
            Act::Read,
            On::Item("shared", "r1"),
            "404",
        ),
        (
            "a Partner Lead invites more people",
            "lead",
            Act::Members,
            On::Workspace("partners"),
            "ok",
        ),
        (
            "a regular Developer joins a Partner Workspace set to the whole team",
            "em",
            Act::Read,
            On::Item("partners", "p1"),
            "404",
        ),
        (
            "Partner Manager",
            "pm",
            Act::Members,
            On::Workspace("partners"),
            "ok",
        ),
        (
            "a stranger reads a public workspace",
            "",
            Act::Read,
            On::Item("public", "x1"),
            "ok",
        ),
        (
            "a stranger runs a request from the server",
            "",
            Act::Run,
            On::Item("public", "x1"),
            "403",
        ),
        (
            "a stranger edits",
            "",
            Act::Edit,
            On::Item("public", "x1"),
            "403",
        ),
        (
            "a stranger on a normal workspace",
            "",
            Act::See,
            On::Workspace("shared"),
            "404",
        ),
    ]);
}

/// Keys, service accounts, people who left.
#[test]
fn keys_service_accounts_and_leavers() {
    check(&[
        (
            "CI edits",
            "k-ci",
            Act::Edit,
            On::Item("shared", "r1"),
            "ok",
        ),
        (
            "CI, same account, read-only key",
            "k-ci-read",
            Act::Edit,
            On::Item("shared", "r1"),
            "403",
        ),
        (
            "CI outside its workspace",
            "k-ci",
            Act::Read,
            On::Item("private", "c1"),
            "404",
        ),
        (
            "a read-only key for one collection",
            "k-link",
            Act::Read,
            On::Item("shared", "r1"),
            "ok",
        ),
        (
            "that key reads another collection",
            "k-link",
            Act::Read,
            On::Item("shared", "c2"),
            "404",
        ),
        (
            "that key reads the c1 with the same ID in the private workspace",
            "k-link",
            Act::Read,
            On::Item("private", "c1"),
            "404",
        ),
        (
            "a Super Admin's narrow key does not widen",
            "k-an-c1",
            Act::Read,
            On::Item("private", "c1"),
            "404",
        ),
        (
            "a Super Admin's narrow key cannot edit",
            "k-an-c1",
            Act::Edit,
            On::Item("shared", "c1"),
            "403",
        ),
        (
            "a run-only key",
            "k-run",
            Act::Run,
            On::Item("shared", "r1"),
            "ok",
        ),
        (
            "an expired key",
            "k-expired",
            Act::Read,
            On::Item("shared", "r1"),
            "401",
        ),
        (
            "a key with a limit this version does not know",
            "k-unknown",
            Act::Read,
            On::Item("shared", "r1"),
            "404",
        ),
        (
            "a key with unreadable limits",
            "k-junk",
            Act::Read,
            On::Item("shared", "r1"),
            "401",
        ),
        (
            "someone who has left, old session",
            "removed",
            Act::Read,
            On::Item("shared", "r1"),
            "401",
        ),
        (
            "a locked account",
            "locked",
            Act::Read,
            On::Item("shared", "r1"),
            "401",
        ),
        (
            "an expired time-limited role",
            "expired",
            Act::Read,
            On::Item("private", "c1"),
            "404",
        ),
        (
            "an unknown role in the table grants nothing",
            "chi",
            Act::Read,
            On::Item("strict", "h1"),
            "404",
        ),
    ]);
}

/// Team rules.
#[test]
fn team_rules() {
    check(&[
        (
            "frozen team: read",
            "chi",
            Act::Read,
            On::Item("frozen", "l1"),
            "ok",
        ),
        (
            "frozen team: export data",
            "chi",
            Act::Export,
            On::Item("frozen", "l1"),
            "ok",
        ),
        (
            "frozen team: edit",
            "chi",
            Act::Edit,
            On::Item("frozen", "l1"),
            "403",
        ),
        (
            "export blocked: an Editor exports",
            "dung",
            Act::Export,
            On::Item("strict", "h1"),
            "403",
        ),
        (
            "unreadable rules fall back to the strictest",
            "giang",
            Act::Export,
            On::Item("broken", "z1"),
            "403",
        ),
    ]);
}

/// A monitor's robot.
#[test]
fn monitor_robots() {
    check(&[
        (
            "the Robot reads the collection it was given",
            "k-robot",
            Act::Read,
            On::Item("shared", "r1"),
            "ok",
        ),
        (
            "the Robot reads another collection in the same workspace",
            "k-robot",
            Act::Read,
            On::Item("shared", "c2"),
            "404",
        ),
        (
            "the Robot edits",
            "k-robot",
            Act::Edit,
            On::Item("shared", "r1"),
            "403",
        ),
    ]);
}

#[test]
fn partners_of_different_companies_do_not_see_each_other() {
    let db = world();
    let access = Access { db: &db, now: NOW };
    let names = |key: &str| {
        let who = access.identify(key.as_bytes()).unwrap();
        let mut list: Vec<_> = access
            .people(&who, "partners")
            .unwrap()
            .into_iter()
            .collect();
        list.sort();
        list.join(",")
    };
    assert_eq!(names("dt1"), "dt1,dt2,lead");
    assert_eq!(names("dt3"), "dt3");
    assert_eq!(names("pm"), "dt1,dt2,dt3,lead");
}

#[test]
fn nobody_gives_more_than_they_have() {
    let db = world();
    let access = Access { db: &db, now: NOW };
    key(&db, "k-ci-write", "ci", r#"{"acts":"write"}"#, None);
    let cases = [
        (
            "an Editor of c1 invites a guest to view c1",
            "giang",
            "guest",
            "root",
            "shared",
            "c1",
            "viewer",
            None,
            "Ok(false)",
        ),
        (
            "an Editor of c1 invites into the whole workspace",
            "giang",
            "em",
            "workspace",
            "shared",
            "",
            "editor",
            None,
            "Err(Denied(Forbidden))",
        ),
        (
            "a guest invites another guest",
            "guest",
            "em",
            "root",
            "shared",
            "c1",
            "viewer",
            None,
            "Err(Denied(Forbidden))",
        ),
        (
            "a Partner Lead invites someone from their own company",
            "lead",
            "dt2",
            "workspace",
            "partners",
            "",
            "partnerViewer",
            Some("acme"),
            "Ok(false)",
        ),
        (
            "a Partner Lead invites under another company's name",
            "lead",
            "dt3",
            "workspace",
            "partners",
            "",
            "partnerViewer",
            Some("beta"),
            "Err(OtherParty)",
        ),
        (
            "a Partner Lead gives edit rights, which they do not have",
            "lead",
            "lead",
            "workspace",
            "partners",
            "",
            "partnerEditor",
            Some("acme"),
            "Err(MoreThanYours)",
        ),
        (
            "a Partner Lead makes themselves Workspace Admin",
            "lead",
            "lead",
            "workspace",
            "partners",
            "",
            "admin",
            Some("acme"),
            "Err(MoreThanYours)",
        ),
        (
            "giving a partner role in an internal workspace",
            "dung",
            "dt1",
            "workspace",
            "shared",
            "",
            "partnerEditor",
            None,
            "Err(NoSuchRole)",
        ),
        (
            "an Admin makes themselves Security Manager",
            "binh",
            "binh",
            "team",
            "t1",
            "",
            "securityManager",
            None,
            "Err(Denied(Forbidden))",
        ),
        (
            "an Admin makes themselves Super Admin",
            "binh",
            "binh",
            "server",
            "",
            "",
            "superAdmin",
            None,
            "Err(Denied(Hidden))",
        ),
        (
            "an Admin gives a private workspace to someone else: allowed, and marked",
            "binh",
            "chi",
            "workspace",
            "private",
            "",
            "admin",
            None,
            "Ok(true)",
        ),
        (
            "a CI write key invites people",
            "k-ci-write",
            "em",
            "root",
            "shared",
            "c1",
            "editor",
            None,
            "Err(Denied(Forbidden))",
        ),
    ];
    for (what, from, holder, scope, place, root, role, party, want) in cases {
        let who = access.identify(from.as_bytes()).unwrap();
        let gift = Gift {
            holder,
            scope,
            place,
            root,
            role,
            party,
        };
        assert_eq!(format!("{:?}", access.give(&who, &gift)), want, "{what}");
    }
}

#[test]
fn only_session_and_api_keys_open_the_door() {
    let db = world();
    exec(&db, "UPDATE credential SET kind = 'reset' WHERE id = 'chi'");
    assert_eq!(ask(&db, "chi", Act::Read, On::Item("shared", "r1")), "401");
    exec(
        &db,
        "UPDATE credential SET kind = 'session', off_at = 1 WHERE id = 'chi'",
    );
    assert_eq!(ask(&db, "chi", Act::Read, On::Item("shared", "r1")), "401");
    exec(&db, "UPDATE credential SET off_at = NULL WHERE id = 'chi'");
    assert_eq!(ask(&db, "chi", Act::Read, On::Item("shared", "r1")), "ok");
}

#[test]
fn a_key_with_an_unknown_limit_does_not_work() {
    let db = world();
    key(&db, "k-new", "chi", r#"{"ipAllow":["10.0.0.1"]}"#, None);
    assert_eq!(
        ask(&db, "k-new", Act::Read, On::Item("shared", "r1")),
        "401"
    );
}

#[test]
fn only_the_super_admin_takes_backups_and_a_backup_key_does_nothing_else() {
    let db = world();
    key(&db, "k-super", "an", r#"{"acts":"backup"}"#, None);
    assert_eq!(ask(&db, "k-super", Act::Backup, On::Server), "ok");
    assert_eq!(
        ask(&db, "k-super", Act::Read, On::Item("shared", "r1")),
        "404"
    );
    assert_eq!(ask(&db, "k-super", Act::ServerSettings, On::Server), "404");
    for who in ["om", "tm", "binh", "dung"] {
        assert_ne!(ask(&db, who, Act::Backup, On::Server), "ok", "{who}");
        assert_ne!(ask(&db, who, Act::Backup, On::Team("t1")), "ok", "{who}");
    }
}

#[test]
fn entering_needs_the_workspace_or_one_top_level_item() {
    let db = world();
    let access = Access { db: &db, now: NOW };
    let enter = |key: &str, ws: &str| {
        let who = access.identify(key.as_bytes()).unwrap();
        access.enter(&who, ws).map(|pass| pass.whole())
    };
    assert_eq!(enter("chi", "shared"), Ok(true));
    // A guest only has c1: they can enter, but do not count as seeing the whole workspace.
    assert_eq!(enter("guest", "shared"), Ok(false));
    assert!(enter("guest", "private").is_err());
    // When the collection is deleted, someone with rights only on it can still enter to hear about
    // it.
    exec(
        &db,
        "UPDATE item SET deleted = 1 WHERE workspace = 'shared' AND id = 'c1'",
    );
    assert_eq!(enter("guest", "shared"), Ok(false));
    exec(
        &db,
        "UPDATE workspace SET removed_at = 1 WHERE id = 'shared'",
    );
    assert!(enter("chi", "shared").is_err());
    let who = access.identify(b"dung").unwrap();
    let back = access.check_removed::<s1post_access::need::Settings>(&who, "shared");
    assert!(back.is_ok());
}

#[test]
fn the_view_mark_follows_only_what_decides_this_person() {
    let db = world();
    let view = |who: &str| {
        let access = Access { db: &db, now: NOW };
        access.view(&access.identify(who.as_bytes()).unwrap(), "shared")
    };
    let before = view("giang");
    assert_eq!(before.len(), 16);
    // Adding an item, or changing rights in another workspace, makes nobody pull everything again.
    common::item(&db, "shared", "c5", "collection", None, "c5");
    grant(
        &db,
        "giang",
        "workspace",
        "private",
        "",
        "editor",
        None,
        None,
    );
    assert_eq!(view("giang"), before);
    grant(&db, "giang", "root", "shared", "c2", "viewer", None, None);
    let after = view("giang");
    assert_ne!(after, before);
    exec(
        &db,
        "UPDATE team SET policy = '{\"blockExport\":true}' WHERE id = 't1'",
    );
    assert_ne!(view("giang"), after);
}

#[test]
fn a_child_key_is_never_wider_than_its_parent() {
    let limits = |json: &str| serde_json::from_str::<s1post_access::Limits>(json).unwrap();
    let narrower =
        |child: &str, parent: &str| s1post_access::narrower(&limits(child), &limits(parent));
    assert!(narrower(r#"{"acts":"read"}"#, "{}"));
    assert!(narrower(r#"{"acts":"run"}"#, r#"{"acts":"write"}"#));
    assert!(!narrower(r#"{"acts":"write"}"#, r#"{"acts":"run"}"#));
    assert!(!narrower("{}", r#"{"acts":"write"}"#));
    assert!(!narrower(r#"{"acts":"backup"}"#, r#"{"acts":"write"}"#));
    assert!(!narrower("{}", r#"{"workspace":"a"}"#));
    assert!(narrower(
        r#"{"workspace":"a","root":"c"}"#,
        r#"{"workspace":"a"}"#
    ));
    assert!(!narrower(r#"{"workspace":"b"}"#, r#"{"workspace":"a"}"#));
}
