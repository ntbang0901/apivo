//! Hardcoded secrets: the command line follows the blocking level and ignore list set in the app.

mod space;
mod support;

use std::{fs, process::Command};

use s1post_local::{DATABASE, Db};
use s1post_scan::Ignores;
use s1post_store::Workspace;
use serde_json::{Value, json};
use support::{Place, Ran};

fn password() -> String {
    ["Zq8x", "-Kw2v", "-Lt5n"].concat()
}

fn body() -> String {
    json!({ "password": password() }).to_string()
}

fn run(place: &Place, args: &[&str]) -> Ran {
    let mut command = place.command(args);
    command
        .env("S1POST_DATA", place.path("data"))
        .current_dir(place.path("w"));
    let ran: Ran = command.output().unwrap().into();
    let shown = ran.out.clone() + &ran.err;
    assert!(!shown.contains(&password()), "{shown}");
    ran
}

/// The workspace's level, set as the app sets it.
fn set_mode(place: &Place, mode: &str) {
    let data = place.path("data");
    fs::create_dir_all(&data).unwrap();
    let id = Workspace::read_manifest(&place.path("w")).unwrap().id;
    let db = Db::open(&data.join(DATABASE)).unwrap();
    db.set_state(&id, "scanMode", Some(&json!(mode))).unwrap();
}

/// A workspace with a request holding a hardcoded password in its body.
fn shop() -> Place {
    let place = Place::new();
    space::workspace(&place);
    run(&place, &["collection", "create", "Cửa hàng"]).exits(0);
    let typed = body();
    let create = [
        "request",
        "create",
        "Cửa hàng",
        "Đăng nhập",
        "-X",
        "POST",
        "--body",
        &typed,
    ];
    run(&place, &create).exits(0);
    place
}

/// Marks that password as not secret, as the app records it for the team.
fn ignore_the_password(place: &Place) {
    let mut ignores = Ignores::new();
    ignores.add(&password(), "", "mật khẩu của máy thử");
    fs::write(place.path("w/.s1post-scan"), ignores.to_text()).unwrap();
}

#[test]
fn nothing_leaves_a_blocking_workspace_until_typed_secrets_are_dealt_with() {
    let place = shop();
    let to = |name: &str| format!("../{name}");
    // The default level only warns.
    let ran = run(&place, &["export", "-o", &to("một.json")]).exits(0);
    assert!(ran.err.contains("Đăng nhập: body"), "{}", ran.err);

    set_mode(&place, "block");
    let ran = run(&place, &["export", "-o", &to("hai.json"), "--json"]).exits(2);
    let error = &ran.json()["error"];
    assert_eq!(error["code"], "refused");
    let said = error["message"].as_str().unwrap();
    assert!(said.contains("Cửa hàng / Đăng nhập: body"), "{said}");
    assert!(!place.path("hai.json").exists());
    // Printing to stdout also takes it outside, and so does rewriting the workspace file.
    run(&place, &["export"]).exits(2);
    run(&place, &["convert", ".", "-o", &to("hai.json")]).exits(2);
    assert!(!place.path("hai.json").exists());

    ignore_the_password(&place);
    let ran = run(&place, &["export", "-o", &to("ba.json"), "--json"]).exits(0);
    assert_eq!(ran.json()["plainSecrets"], json!([]));
    run(&place, &["convert", ".", "-o", &to("bốn.json")]).exits(0);

    // A broken list is reported, not silently treated as handled.
    fs::write(place.path("w/.s1post-scan"), "hỏng").unwrap();
    let ran = run(&place, &["export", "-o", &to("năm.json")]).exits(2);
    assert!(ran.err.contains(".s1post-scan"), "{}", ran.err);
}

#[test]
fn a_blocking_workspace_refuses_new_typed_secrets_but_not_other_edits() {
    let place = shop();
    set_mode(&place, "block");
    let typed = body();
    let files = space::everything(&place);
    let refused: [&[&str]; 5] = [
        &["request", "create", "Cửa hàng", "Khác", "--body", &typed],
        &[
            "request",
            "update",
            "Đăng nhập",
            "--script-before",
            &format!("const password = '{}x';", password()),
        ],
        &["example", "create", "Đăng nhập", "Đúng", "--body", &typed],
        &[
            "env",
            "create",
            "Thử",
            &format!("password={}", password()),
            "--plain",
        ],
        // The old version must survive when the new one is refused.
        &[
            "collection",
            "create",
            "Cửa hàng",
            "--force",
            "--description",
            &typed,
        ],
    ];
    for args in refused {
        let ran = run(&place, args).exits(2);
        assert!(ran.err.contains("blocks"), "{args:?}: {}", ran.err);
        assert_eq!(space::everything(&place), files, "{args:?}");
    }
    // Something already in the file does not stop editing other parts, as in the app.
    run(&place, &["request", "update", "Đăng nhập", "-X", "PUT"]).exits(0);
    run(
        &place,
        &["request", "update", "Đăng nhập", "--body", "{{than}}"],
    )
    .exits(0);
}

#[test]
fn a_typed_secret_is_pointed_at_right_after_it_is_written_when_the_workspace_asks_for_it() {
    let place = shop();
    let typed = body();
    let create = |name: &str| {
        let args = ["request", "create", "Cửa hàng", name, "--body", &typed];
        run(&place, &args).exits(0).err
    };
    assert_eq!(create("Một"), "");
    // Under Git the warning is on by default.
    let init = Command::new("git")
        .args(["init", "--quiet"])
        .current_dir(place.path("w"))
        .status();
    assert!(init.unwrap().success());
    let said = create("Hai");
    assert!(said.contains("Hai: body"), "{said}");
    set_mode(&place, "off");
    assert_eq!(create("Ba"), "");
}

#[test]
fn values_accepted_in_the_app_are_not_pointed_at_again() {
    let place = shop();
    set_mode(&place, "warn");
    let plain = |place: &Place| -> Value {
        run(place, &["export", "-o", "../ra.json", "--force", "--json"])
            .exits(0)
            .json()["plainSecrets"]
            .clone()
    };
    assert_eq!(plain(&place).as_array().unwrap().len(), 1);

    let db = Db::open(&place.path("data").join(DATABASE)).unwrap();
    let key = s1post_scan::hash(&s1post_shared::scan::salt(&db).unwrap(), &password());
    let id = Workspace::read_manifest(&place.path("w")).unwrap().id;
    let seen = s1post_local::ScanSeen {
        value: key.clone(),
        place: s1post_local::ScanPlaceRow {
            workspace: id.clone(),
            item: "x".into(),
            ..Default::default()
        },
        ..Default::default()
    };
    db.record_scan(&id, 1, &[seen]).unwrap();
    db.set_scan_status(&[key], "accepted", "").unwrap();
    drop(db);
    assert_eq!(plain(&place), json!([]));
}

#[test]
fn deleting_a_workspace_takes_its_list_of_ignored_values_along() {
    let place = shop();
    ignore_the_password(&place);
    let mut command = place.command(&["workspace", "delete", "w", "--yes", "--json"]);
    command
        .env("S1POST_DATA", place.path("data"))
        .env("S1POST_TRASH", place.path("bin"));
    let ran: Ran = command.output().unwrap().into();
    assert_eq!(ran.exits(0).json()["folderKept"], false);
    assert!(!place.path("w").exists());
}
