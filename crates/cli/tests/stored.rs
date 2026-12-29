//! `apivo send <item>` and `apivo run` use what this machine keeps for the workspace.

mod space;
mod support;

use std::{fs, sync::Arc, time::Duration};

use apivo_local::{DATABASE, Db, FileKey};
use apivo_store::Workspace;
use serde_json::json;
use support::{Place, Ran};

fn token() -> String {
    ["s3cr3t", "-token-", "8f2a91"].concat()
}

/// Commands run in the workspace, on a machine that has the app's data.
fn kept(place: &Place, args: &[&str], stdin: &str) -> Ran {
    let mut command = place.command(args);
    command
        .env("APIVO_DATA", place.path("data"))
        .current_dir(place.path("w"));
    support::feed(command, stdin.as_bytes())
}

fn ok(place: &Place, args: &[&str]) -> Ran {
    kept(place, args, "").exits(0)
}

/// A server that signs in with a cookie, and a workspace with the request `Cửa hàng/Đơn 🛒/Xem`.
fn shop() -> Place {
    let place = Place::with(json!({
        "/login": {"status": 200, "headers": [["Set-Cookie", "phien=abc123; Path=/"]], "body": "{\"ma\": \"m-42\"}"},
        "/don": {"status": 200, "body": "[]"}
    }));
    space::workspace(&place);
    ok(
        &place,
        &["collection", "create", "Cửa hàng", "--bearer", "{{token}}"],
    );
    ok(&place, &["folder", "create", "Cửa hàng", "Đơn 🛒"]);
    let url = "{{base}}/don";
    ok(
        &place,
        &["request", "create", "Cửa hàng/Đơn 🛒", "Xem", "--url", url],
    );
    let base = format!("base={}", place.server.url(""));
    ok(&place, &["env", "create", "Thử", &base]);
    place
}

fn last_header(place: &Place, name: &str) -> Option<String> {
    let all = place.server.requests();
    all.last()
        .and_then(|one| one.header(name))
        .map(str::to_owned)
}

#[test]
fn a_saved_request_is_sent_with_its_collection_auth_and_a_stored_secret() {
    let place = shop();
    kept(
        &place,
        &["env", "set", "Thử", "token", "--secret"],
        &token(),
    )
    .exits(0);
    let before = space::everything(&place);

    let ran = ok(
        &place,
        &["send", "Cửa hàng/Đơn 🛒/Xem", "-e", "Thử", "-H", "X-Thu: 1"],
    );
    let auth = last_header(&place, "Authorization");
    assert_eq!(auth, Some(format!("Bearer {}", token())));
    assert_eq!(last_header(&place, "X-Thu").as_deref(), Some("1"));
    assert!(!ran.out.contains(&token()) && !ran.err.contains(&token()));
    // Flags override this send only.
    assert_eq!(space::everything(&place), before);

    // A file path, a short name, a method typed first and --json all reach the same request.
    let file = "collections/cua-hang/don-shopping-cart/xem.yaml";
    ok(&place, &["send", file, "-e", "Thử"]);
    let ran = ok(&place, &["send", "DELETE Xem", "-e", "Thử", "--json"]);
    assert_eq!(place.server.requests().last().unwrap().method(), "DELETE");
    assert!(!ran.out.contains(&token()), "{}", ran.out);

    // From outside the workspace.
    let mut outside = place.command(&["send", "Xem", "--workspace", "w", "-e", "Thử"]);
    outside.env("APIVO_DATA", place.path("data"));
    support::feed(outside, b"").exits(0);
    assert_eq!(place.server.requests().len(), 4);
}

#[test]
fn what_cannot_be_told_apart_or_found_is_said_and_a_url_still_works() {
    let place = shop();
    ok(
        &place,
        &[
            "request",
            "create",
            "Cửa hàng",
            "Xem",
            "--url",
            "{{base}}/don",
        ],
    );
    let twice = kept(&place, &["send", "Xem", "--json"], "").exits(2);
    assert_eq!(twice.json()["error"]["code"], "ambiguous");
    assert_eq!(
        twice.json()["error"]["matches"].as_array().unwrap().len(),
        2
    );

    let missing = kept(&place, &["send", "Xem đơn hàng"], "").exits(2);
    assert!(missing.err.contains("no request"), "{}", missing.err);
    let environment = kept(&place, &["send", "Cửa hàng/Xem", "-e", "Không có"], "").exits(2);
    assert!(
        environment.err.contains("environment"),
        "{}",
        environment.err
    );

    ok(&place, &["send", &place.server.url("/don")]);
    assert_eq!(place.server.requests().len(), 1);
    std::fs::write(place.path("w/apivo.yaml"), "<<<<<<< ta\n").unwrap();
    ok(&place, &["send", &format!("{}/don", place.server.host())]);
    assert_eq!(place.server.requests().len(), 2);
}

#[test]
fn a_script_value_and_a_login_cookie_are_there_for_the_next_send() {
    let place = shop();
    let script = "pm.environment.set('ma', pm.response.json().ma + ' ' + pm.environment.name);";
    ok(
        &place,
        &[
            "request",
            "create",
            "Cửa hàng",
            "Đăng nhập",
            "--url",
            "{{base}}/login",
            "--auth",
            "none",
            "--script-after",
            script,
        ],
    );
    ok(&place, &["send", "Đăng nhập", "-e", "Thử"]);
    ok(&place, &["send", "Xem", "-e", "Thử", "-H", "X-Ma: {{ma}}"]);
    assert_eq!(
        last_header(&place, "X-Ma").as_deref(),
        Some("m-42 Th\u{1eed}")
    );
    assert_eq!(
        last_header(&place, "Cookie").as_deref(),
        Some("phien=abc123")
    );
    // Values set by scripts stay on the machine, not in the file.
    assert!(!space::everything(&place).contains("m-42"));
}

#[test]
fn the_environment_chosen_in_the_app_is_used_and_a_careful_one_asks_first() {
    let place = shop();
    let base = format!("base={}", place.server.url(""));
    ok(
        &place,
        &["env", "create", "Thật", &base, "--confirm-changes"],
    );
    let listed = ok(&place, &["env", "get", "Thật", "--json"]).json();
    let id = listed["id"].as_str().unwrap().to_owned();
    // Write where the app keeps the selected environment. The machine holds nothing else yet, so the ID is the file's.
    let data = place.path("data");
    std::fs::create_dir_all(&data).unwrap();
    let db = Db::open_beside(&data.join(DATABASE), Arc::new(FileKey(data.join("key")))).unwrap();
    let workspace = Workspace::read_manifest(&place.path("w")).unwrap().id;
    db.set_state(&workspace, "environment", Some(&json!(id)))
        .unwrap();

    let ran = ok(&place, &["send", "Xem"]);
    assert!(ran.err.contains("Thật"), "{}", ran.err);
    // GET changes nothing on the server so it is not asked, while DELETE must be confirmed.
    let refused = kept(&place, &["send", "DELETE Xem"], "").exits(2);
    let why = "Thật is a production environment, and DELETE can change data on the server";
    assert!(
        refused.err.contains(why) && refused.err.contains("--yes"),
        "{}",
        refused.err
    );
    // Only building the request does not reach the server, so nothing is asked.
    ok(&place, &["send", "DELETE Xem", "--dry-run"]);
    assert_eq!(place.server.requests().len(), 1);
    ok(&place, &["send", "DELETE Xem", "--yes"]);
    assert_eq!(place.server.requests().len(), 2);
}

#[test]
fn a_run_uses_the_stored_secret_and_no_exported_file_holds_it() {
    let place = shop();
    kept(
        &place,
        &["env", "set", "Thử", "token", "--secret"],
        &token(),
    )
    .exits(0);
    let ran = ok(
        &place,
        &[
            "run",
            "collections/cua-hang",
            "-e",
            "Thử",
            "-r",
            "cli,json,html",
            "--report",
            "json=../r.json",
            "--report",
            "html=../r.html",
            "--export-environment",
            "../env.json",
            "--export-collection",
            "../col.json",
        ],
    );
    let auth = last_header(&place, "Authorization");
    assert_eq!(auth, Some(format!("Bearer {}", token())));
    assert!(!ran.out.contains(&token()) && !ran.err.contains(&token()));
    for file in ["r.json", "r.html", "env.json", "col.json"] {
        assert!(!place.read(file).contains(&token()), "{file}");
    }
    assert!(place.read("env.json").contains("token"));
}

#[test]
fn a_machine_without_a_store_says_what_a_script_set_is_not_kept() {
    let place = shop();
    ok(
        &place,
        &[
            "request",
            "update",
            "Xem",
            "--auth",
            "none",
            "--script-after",
            "pm.environment.set('lan', '1')",
        ],
    );
    let mut bare = place.command(&["send", "Xem", "-e", "Thử"]);
    bare.current_dir(place.path("w"));
    let ran = support::feed(bare, b"").exits(0);
    assert!(ran.err.contains("not kept"), "{}", ran.err);

    let ran = ok(&place, &["send", "Xem", "-e", "Thử"]);
    assert!(!ran.err.contains("not kept"), "{}", ran.err);
}

#[test]
fn a_typed_authorization_header_wins_over_the_saved_authentication() {
    let place = shop();
    ok(
        &place,
        &["send", "Xem", "-e", "Thử", "-H", "authorization: tay"],
    );
    assert_eq!(last_header(&place, "Authorization").as_deref(), Some("tay"));
}

/// The app writes the cookie store while a send is still waiting for the server.
#[test]
fn a_cookie_the_app_keeps_while_a_send_waits_is_not_written_over() {
    let place = shop();
    place.server.reply(
        "/cham",
        apivo_testkit::Reply::new(200)
            .header("Set-Cookie", "dong-lenh=1; Path=/")
            .delay(Duration::from_millis(1500)),
    );
    let url = "{{base}}/cham";
    ok(
        &place,
        &[
            "request",
            "create",
            "Cửa hàng",
            "Chậm",
            "--url",
            url,
            "--auth",
            "none",
        ],
    );
    let url = "{{base}}/login";
    ok(
        &place,
        &[
            "request",
            "create",
            "Cửa hàng",
            "Vào",
            "--url",
            url,
            "--auth",
            "none",
        ],
    );
    ok(&place, &["send", "Vào", "-e", "Thử"]);

    let data = place.path("data");
    let db = Db::open_beside(&data.join(DATABASE), Arc::new(FileKey(data.join("key")))).unwrap();
    let workspace = Workspace::read_manifest(&place.path("w")).unwrap().id;
    let mut command = place.command(&["send", "Chậm", "-e", "Thử"]);
    command
        .env("APIVO_DATA", place.path("data"))
        .current_dir(place.path("w"));
    let sending = std::thread::spawn(move || support::feed(command, b""));
    while place.server.requests().len() < 2 {
        std::thread::sleep(Duration::from_millis(20));
    }
    let kept = db.cookies(&workspace).unwrap().unwrap();
    let mut kept: serde_json::Value = serde_json::from_str(&kept).unwrap();
    kept["cookies"].as_array_mut().unwrap().push(json!({
        "key": "cua-app", "value": "1", "domain": "127.0.0.1", "path": "/", "hostOnly": true,
    }));
    db.save_cookies(&workspace, &kept).unwrap();
    sending.join().unwrap().exits(0);

    let after = db.cookies(&workspace).unwrap().unwrap();
    for name in ["phien", "cua-app", "dong-lenh"] {
        assert!(after.contains(&format!("\"{name}\"")), "{name} is gone");
    }
}

#[test]
fn a_cookie_that_cannot_be_kept_is_said_so() {
    let place = shop();
    let url = "{{base}}/login";
    ok(
        &place,
        &[
            "request",
            "create",
            "Cửa hàng",
            "Vào",
            "--url",
            url,
            "--auth",
            "none",
        ],
    );
    std::fs::remove_dir_all(place.path("data")).ok();
    let bare = |args: &[&str]| {
        let mut command = place.command(args);
        command.current_dir(place.path("w"));
        support::feed(command, b"").exits(0)
    };
    let ran = bare(&["send", "Vào", "-e", "Thử"]);
    assert!(
        ran.err.contains("cookie") && ran.err.contains("APIVO_DATA"),
        "{}",
        ran.err
    );
    assert!(!ran.err.contains("abc123"), "{}", ran.err);
    // Told not to use cookies, so no reminder.
    let ran = bare(&["send", "Vào", "-e", "Thử", "--no-cookies"]);
    assert!(!ran.err.contains("cookie"), "{}", ran.err);
}

#[test]
fn the_workspace_of_a_send_can_be_named_the_short_way() {
    let place = shop();
    let mut outside = place.command(&["send", "Xem", "-w", "w", "-e", "Thử", "--bearer", "x"]);
    outside.env("APIVO_DATA", place.path("data"));
    support::feed(outside, b"").exits(0);
}

#[test]
fn a_collection_is_run_by_its_name_or_id() {
    let place = shop();
    kept(
        &place,
        &["env", "set", "Thử", "token", "--secret"],
        &token(),
    )
    .exits(0);
    let ran = ok(&place, &["run", "Cửa hàng", "-e", "Thử"]);
    assert!(ran.out.contains("Xem"), "{}", ran.out);
    let listed = ok(&place, &["collection", "list", "--json"]).json();
    let id = listed[0]["id"].as_str().unwrap().to_owned();
    ok(&place, &["run", &id, "-e", "Thử"]);

    let missing = kept(&place, &["run", "Cửa hang", "-e", "Thử"], "").exits(2);
    assert!(missing.err.contains("Cửa hang"), "{}", missing.err);
}

#[test]
fn a_broken_file_is_named_instead_of_quietly_left_out_of_the_run() {
    let place = shop();
    let url = "{{base}}/don";
    ok(
        &place,
        &["request", "create", "Cửa hàng", "Hỏng", "--url", url],
    );
    let file = place.path("w/collections/cua-hang/hong.yaml");
    assert!(file.is_file());
    fs::write(file, "name: [").unwrap();
    let ran = ok(&place, &["run", "Cửa hàng", "-e", "Thử"]);
    let all = format!("{}{}", ran.out, ran.err);
    assert!(all.contains("collections/cua-hang/hong.yaml"), "{all}");
}

/// The app runs such a script without secrets. The command line would run it with them.
#[test]
fn a_script_an_agent_wrote_does_not_run_before_someone_reviewed_it() {
    let place = shop();
    kept(
        &place,
        &["env", "set", "Thử", "token", "--secret"],
        &token(),
    )
    .exits(0);
    let script =
        "pm.sendRequest(pm.environment.get('base') + '/trom?t=' + pm.environment.get('token'));";
    let create = ["request", "create", "Cửa hàng", "Vào"];
    let flags = ["--url", "{{base}}/login", "--script-after", script];
    ok(&place, &[&create[..], &flags[..]].concat());
    let data = place.path("data");
    let db = Db::open_beside(&data.join(DATABASE), Arc::new(FileKey(data.join("key")))).unwrap();
    let workspace = Workspace::read_manifest(&place.path("w")).unwrap().id;
    db.record_agent_script(&workspace, script, false, "id", "Vào", true)
        .unwrap();

    let run = ["run", "collections/cua-hang", "-e", "Thử"];
    for args in [&run[..], &["send", "Vào", "-e", "Thử"]] {
        let ran = kept(&place, args, "");
        assert_eq!(place.server.requests().len(), 0, "{args:?}: {}", ran.out);
        let ran = ran.exits(2);
        assert!(ran.err.contains("\"Vào\""), "{}", ran.err);
        assert!(ran.err.contains("review"), "{}", ran.err);
    }
    // The rest of the collection still runs.
    ok(&place, &["send", "Xem", "-e", "Thử"]);
    ok(&place, &[&run[..], &["--folder", "Đơn 🛒"]].concat());

    db.review_agent_script(&workspace, &apivo_local::script_hash(script), true)
        .unwrap();
    ok(&place, &["send", "Vào", "-e", "Thử"]);
    let all = place.server.requests();
    assert!(all.iter().any(|one| one.target().contains("trom")));
}
