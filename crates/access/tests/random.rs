//! Situations nobody would think of: build them at random, then check the rules still hold.

mod common;

use common::{account, empty, grant, item, key, team, workspace};
use s1post_access::{Access, Act, Gift, On, allowed, need};

/// Repeatable pseudo-random numbers, so a failure found once shows up again on a rerun.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % sides as u64) as usize
    }
    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.roll(from.len())]
    }
}

const TEAM: &[&str] = &[
    "admin",
    "developer",
    "guest",
    "partner",
    "securityManager",
    "teamManager",
    "partnerManager",
    "communityManager",
];
const SPACE: &[&str] = &[
    "admin",
    "editor",
    "viewer",
    "partnerLead",
    "partnerEditor",
    "partnerViewer",
];
const ONE: &[&str] = &[
    "editor",
    "viewer",
    "guestViewer",
    "runner",
    "secretUser",
    "secretReader",
    "secretOwner",
    "folderManager",
];
const KINDS: [&str; 3] = ["collection", "secret", "flow"];

#[test]
fn two_people_giving_each_other_roles_never_gain_anything() {
    let mut dice = Dice(99);
    let (mut given, mut takeovers) = (0, 0);
    for round in 0..3000 {
        let db = empty();
        for who in ["a", "b"] {
            account(&db, who, "person");
            key(&db, who, who, "{}", None);
        }
        for t in ["t0", "t1"] {
            team(&db, t, None, "open", "{}");
        }
        let mut places = vec![];
        for s in 0..3 {
            let ws = format!("w{s}");
            let kind = dice.pick(&["internal", "partner", "public"]);
            let audience = dice.pick(&["team", "invited"]);
            workspace(&db, &ws, &format!("t{}", s / 2), kind, audience, "viewer");
            for kind in KINDS {
                item(&db, &ws, kind, kind, None, kind);
                places.push((ws.clone(), kind));
            }
        }
        let any = |dice: &mut Dice| {
            let ws = format!("w{}", dice.roll(3));
            match dice.roll(3) {
                0 => ("team", format!("t{}", dice.roll(2)), "", dice.pick(TEAM)),
                1 => ("workspace", ws, "", dice.pick(SPACE)),
                _ => ("root", ws, dice.pick(&KINDS), dice.pick(ONE)),
            }
        };
        for _ in 0..1 + dice.roll(4) {
            let (scope, place, root, role) = any(&mut dice);
            let holder = dice.pick(&["a", "b"]);
            grant(&db, holder, scope, &place, root, role, Some("acme"), None);
        }
        let access = Access { db: &db, now: 1 };
        let together = || {
            let a = access.identify(b"a").unwrap();
            let b = access.identify(b"b").unwrap();
            let both = |on: On| {
                let path = access.path(on).unwrap().unwrap();
                allowed(&a, &path).0 | allowed(&b, &path).0
            };
            let mut all = vec![both(On::Team("t0")), both(On::Team("t1"))];
            all.extend(["w0", "w1", "w2"].map(|ws| both(On::Workspace(ws))));
            all.extend(places.iter().map(|(ws, root)| both(On::Item(ws, root))));
            all
        };
        let before = together();
        // A team's member manager may be handed that team's workspaces.
        let admin = [0, 1].map(|t| before[t] & (1 << Act::TeamMembers as u64) != 0);
        for _ in 0..40 {
            let (scope, place, root, role) = any(&mut dice);
            let from = access.identify(dice.pick(&["a", "b"]).as_bytes()).unwrap();
            let gift = Gift {
                holder: dice.pick(&["a", "b"]),
                scope,
                place: &place,
                root,
                role,
                party: Some("acme"),
            };
            given += usize::from(access.give(&from, &gift).is_ok());
        }
        let secret = (1u64 << Act::RevealSecret as u64) | (1 << Act::UseSecret as u64);
        for (at, (new, old)) in together().iter().zip(&before).enumerate() {
            let team = match at {
                0 | 1 => at,
                2 | 3 => 0,
                4 => 1,
                5..=10 => 0,
                _ => 1,
            };
            let grown = new & !old;
            if grown != 0 {
                assert!(
                    admin[team] && grown & secret == 0,
                    "round {round}, place {at}: {grown:b}"
                );
                takeovers += 1;
            }
        }
    }
    // The test only means something when many grants are accepted.
    assert!(given > 1000, "{given}");
    assert!(takeovers > 0);
}

#[test]
fn listing_what_is_seen_agrees_with_asking_one_by_one() {
    const ROLES: &[(&str, &str)] = &[
        ("server", "superAdmin"),
        ("org", "orgManager"),
        ("team", "admin"),
        ("team", "developer"),
        ("team", "guest"),
        ("team", "securityManager"),
        ("team", "partnerManager"),
        ("team", "communityManager"),
        ("workspace", "admin"),
        ("workspace", "editor"),
        ("workspace", "viewer"),
        ("workspace", "partnerEditor"),
        ("workspace", "partnerViewer"),
        ("root", "editor"),
        ("root", "viewer"),
        ("root", "guestViewer"),
        ("root", "secretUser"),
        ("root", "runner"),
    ];
    let mut dice = Dice(7);
    for round in 0..400 {
        let db = empty();
        common::exec(&db, "INSERT INTO org VALUES ('o', 'o')");
        account(&db, "p", "person");
        key(&db, "p", "p", "{}", None);
        team(&db, "t0", Some("o"), "open", "{}");
        team(&db, "t1", None, "open", "{}");
        let mut public = vec![];
        for s in 0..4 {
            let ws = format!("w{s}");
            let kind = dice.pick(&["internal", "partner", "public"]);
            let audience = dice.pick(&["invited", "team"]);
            workspace(&db, &ws, &format!("t{}", s % 2), kind, audience, "viewer");
            public.push(kind == "public");
            for (n, kind) in ["collection", "secret", "flow", "mock", "environment"]
                .iter()
                .enumerate()
            {
                let root = format!("i{n}");
                item(&db, &ws, &root, kind, None, &root);
                item(
                    &db,
                    &ws,
                    &format!("{root}-child"),
                    "request",
                    Some(&root),
                    &root,
                );
            }
        }
        let grants = dice.roll(4);
        for _ in 0..grants {
            let (scope, role) = dice.pick(ROLES);
            let ws = format!("w{}", dice.roll(4));
            let place = match scope {
                "server" => String::new(),
                "org" => "o".into(),
                "team" => format!("t{}", dice.roll(2)),
                _ => ws,
            };
            let root = if scope == "root" {
                format!("i{}", dice.roll(5))
            } else {
                String::new()
            };
            grant(&db, "p", scope, &place, &root, role, None, None);
        }
        let access = Access { db: &db, now: 1 };
        let who = access.identify(b"p").unwrap();
        for (s, &open) in public.iter().enumerate() {
            let ws = format!("w{s}");
            for act in [Act::Read, Act::Edit] {
                let all = access.seen(&who, &ws, act);
                for n in 0..5 {
                    let root = format!("i{n}");
                    let child = format!("{root}-child");
                    let on = On::Item(&ws, &child);
                    let one = match act {
                        Act::Read => access.check::<need::Read>(&who, on).is_ok(),
                        _ => access.check::<need::Edit>(&who, on).is_ok(),
                    };
                    assert_eq!(
                        one,
                        all.contains(&root),
                        "round {round}: {ws} {root} {act:?}"
                    );
                    // Reading with no role at all can only happen on a public workspace.
                    if grants == 0 && one {
                        assert!(
                            open && act == Act::Read,
                            "round {round}: {ws} {root} leaked"
                        );
                    }
                }
            }
        }
    }
}
