//! More than one person on a server: accounts made with `apivo-server member`, what each role may
//! do, and turning someone off.

use std::{path::Path, process::Output, time::Duration};

use apivo_server::testing::{Person, TestServer, WORKSPACE};
use serde_json::{Value, json};

use crate::binary::{run, text};

const PASSWORD: &str = "a password of their own, long";
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

fn member(data: &Path, args: &[&str]) -> Output {
    run(data, &[&["member"], args].concat(), "")
}

fn said(done: &Output) -> String {
    text(&done.stdout) + &text(&done.stderr)
}

fn code_in(printed: &str) -> String {
    printed
        .split_whitespace()
        .find(|word| word.starts_with("s1p_"))
        .unwrap_or_else(|| panic!("no one-time code: {printed}"))
        .to_owned()
}

/// What the app does with the message: the code once, then a password of one's own.
async fn join(server: &TestServer, login: &str, code: &str) -> Person {
    let nobody = server.anonymous();
    let chosen = json!({ "token": code, "password": PASSWORD, "login": login });
    let (status, body) = nobody.call("POST", "/password/reset", chosen).await;
    assert_eq!(status, 200, "{body}");
    sign_in(server, login).await
}

async fn sign_in(server: &TestServer, login: &str) -> Person {
    let nobody = server.anonymous();
    let body = json!({ "login": login, "password": PASSWORD, "stay": true });
    let (status, body) = nobody.call("POST", "/login", body).await;
    assert_eq!(status, 200, "{body}");
    nobody.with(body["token"].as_str().unwrap())
}

async fn added(server: &TestServer, login: &str, role: &str) -> Person {
    let done = member(server.data(), &["add", login, "--role", role]);
    assert!(done.status.success(), "{}", said(&done));
    join(server, login, &code_in(&text(&done.stdout))).await
}

async fn shared(server: &TestServer, id: &str, audience: &str, team_role: &str) {
    let owner = &server.owner;
    if id != WORKSPACE {
        let (status, body) = owner
            .call("POST", "/workspaces", json!({ "name": id, "id": id }))
            .await;
        assert_eq!(status, 200, "{body}");
    }
    let path = format!("/workspaces/{id}");
    let change = json!({ "audience": audience, "teamRole": team_role });
    let (status, body) = owner.call("PATCH", &path, change).await;
    assert_eq!(status, 200, "{body}");
}

async fn seen(who: &Person) -> Vec<String> {
    let (status, body) = who.get("/workspaces").await;
    assert_eq!(status, 200, "{body}");
    let mut ids: Vec<String> = body
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["id"].as_str().unwrap().to_owned())
        .collect();
    ids.sort();
    ids
}

async fn can(who: &Person, workspace: &str) -> Vec<String> {
    let (status, body) = who.get(&format!("/workspaces/{workspace}")).await;
    assert_eq!(status, 200, "{body}");
    serde_json::from_value(body["can"].clone()).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_member_gets_a_message_and_chooses_their_own_password() {
    let server = TestServer::start().await;
    let done = member(server.data(), &["add", "Linh", "--name", "Trần Linh 🌿"]);
    let printed = text(&done.stdout);
    assert!(done.status.success(), "{}", said(&done));
    let invite = format!("apivo://server?at=https://127.0.0.1:0&cert={}", server.pin);
    let link = invite.split("https").next().unwrap();
    assert!(printed.contains(link), "{printed}");
    assert!(printed.contains(&server.pin), "{printed}");
    assert!(printed.contains("linh"), "{printed}");
    assert!(printed.contains("7 days"), "{printed}");
    let code = code_in(&printed);

    // Without a password there is nothing to sign in with yet.
    let body = json!({ "login": "linh", "password": code, "stay": true });
    assert_eq!(server.anonymous().call("POST", "/login", body).await.0, 401);
    // A code typed under the wrong name is left unused.
    let wrong = json!({ "token": code, "password": PASSWORD, "login": "an" });
    let (status, body) = server
        .anonymous()
        .call("POST", "/password/reset", wrong)
        .await;
    assert_eq!(status, 400, "{body}");
    // The server saw it at once: no restart between the command and this.
    let linh = join(&server, "LINH", &code).await;
    let (_, me) = linh.get("/me").await;
    assert_eq!(me["account"]["name"], "Trần Linh 🌿");
    assert_eq!(me["roles"][0]["role"], "developer");
    // It worked once.
    let again = json!({ "token": code, "password": PASSWORD });
    assert_eq!(
        server
            .anonymous()
            .call("POST", "/password/reset", again)
            .await
            .0,
        400
    );
    // Neither the code nor the password is written down.
    let log = server.log().join("\n");
    assert!(!log.contains(&code) && !log.contains(PASSWORD));
    let (_, audit) = server.owner.get("/audit").await;
    let audit = audit.to_string();
    assert!(audit.contains("member.add"), "{audit}");
    assert!(!audit.contains(&code), "{audit}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_code_that_is_not_used_in_time_stops_working() {
    let server = TestServer::start().await;
    let done = member(server.data(), &["add", "linh"]);
    let code = code_in(&text(&done.stdout));
    server.clock.advance(8 * DAY);
    let late = json!({ "token": code, "password": PASSWORD });
    let (status, body) = server
        .anonymous()
        .call("POST", "/password/reset", late)
        .await;
    assert_eq!(status, 400, "{body}");
    // A fresh one comes from the same command as for a forgotten password.
    let again = run(server.data(), &["reset-password", "linh"], "");
    assert!(again.status.success(), "{}", said(&again));
    let printed = text(&again.stdout);
    assert!(!printed.contains("/reset?"), "{printed}");
    assert!(printed.contains("apivo://server?at="), "{printed}");
}

#[tokio::test(flavor = "multi_thread")]
async fn names_are_taken_whatever_their_letter_case() {
    let server = TestServer::start().await;
    assert!(member(server.data(), &["add", "Linh"]).status.success());
    for taken in ["linh", "LINH", " Linh ", "An"] {
        let done = member(server.data(), &["add", taken]);
        assert!(!done.status.success(), "{taken}");
        let why = text(&done.stderr);
        assert!(why.contains("already"), "{why}");
        assert!(why.contains("letter case"), "{why}");
    }
    for bad in ["", "   "] {
        let done = member(server.data(), &["add", bad]);
        assert!(!done.status.success(), "{bad:?}");
    }
    let done = member(server.data(), &["add", "minh", "--role", "superAdmin"]);
    assert!(!done.status.success(), "{}", said(&done));
    let done = member(server.data(), &["role", "nobody", "admin"]);
    assert!(text(&done.stderr).contains("no account"), "{}", said(&done));
}

/// What each role offered by the command may do, asked of the running server.
#[tokio::test(flavor = "multi_thread")]
async fn each_role_may_do_its_part_and_no_more() {
    let server = TestServer::start().await;
    shared(&server, WORKSPACE, "team", "editor").await;
    shared(&server, "read-only", "team", "viewer").await;
    shared(&server, "owners-own", "invited", "viewer").await;
    let dev = added(&server, "dev", "developer").await;
    let admin = added(&server, "boss", "admin").await;
    let lead = added(&server, "lead", "team-manager").await;

    assert_eq!(seen(&dev).await, ["read-only", WORKSPACE]);
    // An admin looks after people: they learn a private workspace exists, not what is in it.
    assert_eq!(seen(&admin).await, ["owners-own", "read-only", WORKSPACE]);
    assert_eq!(seen(&lead).await, ["owners-own", "read-only", WORKSPACE]);

    for who in [&dev, &admin, &lead] {
        let rights = can(who, WORKSPACE).await;
        for act in ["read", "edit", "create", "remove"] {
            assert!(rights.iter().any(|one| one == act), "{act}: {rights:?}");
        }
    }
    let rights = can(&dev, "read-only").await;
    assert!(rights.contains(&"read".into()) && !rights.contains(&"edit".into()));
    assert!(!can(&admin, "owners-own").await.contains(&"read".into()));
    assert!(can(&lead, "owners-own").await.contains(&"edit".into()));

    // Nobody but a manager or the workspace's own admin changes who can open it.
    let open = json!({ "audience": "team", "teamRole": "editor" });
    let path = "/workspaces/read-only";
    assert_eq!(dev.call("PATCH", path, open.clone()).await.0, 403);
    assert_eq!(admin.call("PATCH", path, open.clone()).await.0, 403);
    assert_eq!(dev.call("DELETE", path, Value::Null).await.0, 403);

    // Everyone may start a workspace of their own, and it starts private.
    for (who, id) in [(&dev, "by-dev"), (&admin, "by-boss"), (&lead, "by-lead")] {
        let new = json!({ "name": id, "id": id });
        let (status, body) = who.call("POST", "/workspaces", new).await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(body["audience"], "invited");
    }
    assert!(!seen(&dev).await.contains(&"by-boss".into()));

    // Team settings and the audit log are for those who manage people.
    assert_eq!(dev.get("/team/key-policy").await.0, 403);
    assert_eq!(dev.get("/audit").await.0, 403);
    for who in [&admin, &lead] {
        assert_eq!(who.get("/team/key-policy").await.0, 200);
        assert_eq!(who.get("/audit").await.0, 200);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_role_change_is_felt_at_once() {
    let server = TestServer::start().await;
    let linh = added(&server, "linh", "developer").await;
    assert_eq!(linh.get("/audit").await.0, 403);
    let done = member(server.data(), &["role", "Linh", "admin"]);
    assert!(done.status.success(), "{}", said(&done));
    assert_eq!(linh.get("/audit").await.0, 200);
    assert!(
        member(server.data(), &["role", "linh", "developer"])
            .status
            .success()
    );
    assert_eq!(linh.get("/audit").await.0, 403);
}

#[tokio::test(flavor = "multi_thread")]
async fn turning_someone_off_takes_every_key_away_at_once_and_nobody_elses() {
    let server = TestServer::start().await;
    shared(&server, WORKSPACE, "team", "editor").await;
    let linh = added(&server, "linh", "developer").await;
    let minh = added(&server, "minh", "developer").await;
    let second_machine = sign_in(&server, "linh").await;
    let made = json!({ "name": "pipeline", "limits": {} });
    let (status, _) = linh
        .call("POST", "/me/confirm", json!({ "password": PASSWORD }))
        .await;
    assert_eq!(status, 200);
    let (status, body) = linh.call("POST", "/keys", made).await;
    assert_eq!(status, 200, "{body}");
    let key = linh.with(body["token"].as_str().unwrap());
    assert_eq!(key.get("/me").await.0, 200);

    let tag = linh.get("/changes").await.1["tag"]
        .as_str()
        .unwrap()
        .to_owned();
    let waiting = {
        let (linh, tag) = (linh.clone(), tag.clone());
        tokio::spawn(async move { linh.get(&format!("/changes?tag={tag}&wait=25")).await })
    };
    tokio::time::sleep(Duration::from_millis(500)).await;

    let done = member(server.data(), &["off", "LINH"]);
    assert!(done.status.success(), "{}", said(&done));
    for dead in [&linh, &second_machine, &key] {
        assert_eq!(dead.get("/me").await.0, 401);
        assert_eq!(dead.get("/workspaces").await.0, 401);
        let push = format!("/workspaces/{WORKSPACE}/push");
        assert_eq!(dead.call("POST", &push, json!({})).await.0, 401);
    }
    let body = json!({ "login": "linh", "password": PASSWORD });
    assert_eq!(server.anonymous().call("POST", "/login", body).await.0, 401);
    // The request that was already waiting learns nothing more: a colleague's change wakes it.
    let new = json!({ "name": "new", "id": "after" });
    assert_eq!(minh.call("POST", "/workspaces", new).await.0, 200);
    assert_eq!(waiting.await.unwrap().0, 401);
    assert_eq!(minh.get("/me").await.0, 200);
    assert_eq!(server.owner.get("/me").await.0, 200);

    let list = text(&member(server.data(), &["list"]).stdout);
    let line = list.lines().find(|line| line.starts_with("linh")).unwrap();
    assert!(line.contains("off"), "{list}");
    let taken = member(server.data(), &["add", "linh"]);
    assert!(
        text(&taken.stderr).contains("member on"),
        "{}",
        said(&taken)
    );
    let reset = run(server.data(), &["reset-password", "linh"], "");
    assert!(
        text(&reset.stderr).contains("member on"),
        "{}",
        said(&reset)
    );

    // Back on: the password still works, the old keys stay dead.
    assert!(member(server.data(), &["on", "linh"]).status.success());
    assert_eq!(sign_in(&server, "linh").await.get("/me").await.0, 200);
    assert_eq!(linh.get("/me").await.0, 401);
    assert_eq!(key.get("/me").await.0, 401);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_last_owner_stays_an_owner() {
    let server = TestServer::start().await;
    for args in [&["off", "an"][..], &["role", "An", "developer"]] {
        let done = member(server.data(), args);
        assert!(!done.status.success(), "{args:?}");
        assert!(text(&done.stderr).contains("owner"), "{}", said(&done));
    }
    assert_eq!(server.owner.get("/me").await.0, 200);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_list_says_who_is_here() {
    let server = TestServer::start().await;
    let done = member(server.data(), &["add", "newcomer", "--role", "admin"]);
    assert!(done.status.success());
    added(&server, "linh", "developer").await;
    let list = text(&member(server.data(), &["list"]).stdout);
    let line = |name: &str| {
        list.lines()
            .find(|line| line.starts_with(name))
            .unwrap_or_else(|| panic!("{name}: {list}"))
            .split_whitespace()
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    assert_eq!(line("an")[1..3], ["owner", "active"], "{list}");
    assert_eq!(line("linh")[1..4], ["developer", "active", "1"], "{list}");
    assert_eq!(line("newcomer")[1..4], ["admin", "invited", "0"], "{list}");
}

#[test]
fn a_folder_without_an_owner_takes_no_members() {
    let dir = tempfile::tempdir().unwrap();
    for args in [&["add", "linh"][..], &["list"], &["off", "linh"]] {
        let done = member(dir.path(), args);
        assert!(!done.status.success());
        assert!(text(&done.stderr).contains("setup"), "{}", said(&done));
    }
    assert!(!dir.path().join("server.db").exists());
}

/// Checking a password takes a while. Someone turned off, or given another password, in the middle
/// of it must not end up with a session that comes alive once the account is back on.
#[tokio::test(flavor = "multi_thread")]
async fn a_sign_in_under_way_does_not_outlive_being_turned_off_or_a_new_password() {
    let server = TestServer::start().await;
    added(&server, "linh", "developer").await;
    for change in [
        &["member", "off", "linh"][..],
        &["reset-password", "linh", "--password-stdin"],
    ] {
        // Only two passwords are checked at a time, so these keep the next one waiting.
        let mut strangers = tokio::task::JoinSet::new();
        for n in 0..12 {
            let nobody = server.anonymous();
            strangers.spawn(async move {
                let body = json!({ "login": format!("nobody {n}"), "password": PASSWORD });
                nobody.call("POST", "/login", body).await.0
            });
        }
        tokio::time::sleep(Duration::from_millis(30)).await;
        let nobody = server.anonymous();
        let signing_in = tokio::spawn(async move {
            let body = json!({ "login": "linh", "password": PASSWORD, "stay": true });
            nobody.call("POST", "/login", body).await
        });
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(
            !signing_in.is_finished(),
            "the sign-in was over too soon to tell"
        );
        let done = run(server.data(), change, "another long password");
        assert!(done.status.success(), "{}", said(&done));
        let (status, body) = signing_in.await.unwrap();
        assert_eq!(status, 401, "{change:?}: {body}");
        strangers.join_all().await;
        assert!(member(server.data(), &["on", "linh"]).status.success());
        // The next round starts from the known password again, without the count of failures.
        run(
            server.data(),
            &["reset-password", "linh", "--password-stdin"],
            PASSWORD,
        );
        server.clock.advance(Duration::from_secs(60 * 60));
    }
}

/// The longest name allowed, in letters that take three bytes each.
#[tokio::test(flavor = "multi_thread")]
async fn every_name_that_can_be_added_can_sign_in() {
    let server = TestServer::start().await;
    let long = "ệ".repeat(100);
    let linh = added(&server, &long, "developer").await;
    assert_eq!(linh.get("/me").await.1["account"]["login"], long);
    let done = member(server.data(), &["add", &"ệ".repeat(101)]);
    assert!(!done.status.success(), "{}", said(&done));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_that_cannot_be_made_leaves_no_account_behind() {
    let server = TestServer::start().await;
    let settings = server.data().join("server.yaml");
    let before = std::fs::read(&settings).unwrap();
    std::fs::write(&settings, "adress: https://a.test\n").unwrap();
    let done = member(server.data(), &["add", "linh"]);
    assert!(!done.status.success(), "{}", said(&done));
    assert!(text(&done.stderr).contains("adress"), "{}", said(&done));
    std::fs::write(&settings, before).unwrap();
    // Not "already taken": the first try would have kept the account and lost its code.
    added(&server, "linh", "developer").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn turning_on_and_off_says_what_really_happened() {
    let server = TestServer::start().await;
    assert!(
        member(server.data(), &["add", "Linh Trần"])
            .status
            .success()
    );
    let says = |act: &str| text(&member(server.data(), &[act, "linh trần"]).stdout);
    assert!(says("on").contains("was not off"));
    assert!(says("off").contains("every key is revoked"));
    assert!(says("off").contains("already off"));
    let on = says("on");
    // The suggested command can be pasted as it is.
    assert!(on.contains("reset-password 'linh trần'"), "{on}");
}
