//! `s1post workspace`, `s1post init` and `s1post status`.

mod space;
mod support;

use std::{fs, process, sync::Arc};

use s1post_local::{ChangeKind, DATABASE, Db, FileKey, ItemVersion};
use s1post_store::Workspace;
use serde_json::{Value, json};
use support::{Place, Ran};

const SPEC: &str = "openapi: 3.0.0\ninfo: {title: Kho hàng, version: '1'}\npaths:\n  /hang:\n    get:\n      summary: Liệt kê hàng\n      responses: {'200': {description: ok}}\n";

/// Commands run in `dir`, on a machine with the app's data and a trash of its own for the test.
fn at(place: &Place, dir: &str, args: &[&str]) -> Ran {
    let mut command = place.command(args);
    command
        .env("S1POST_DATA", place.path("data"))
        .env("S1POST_TRASH", place.path("bin"))
        .current_dir(place.path(dir));
    support::feed(command, b"")
}

fn ok(place: &Place, dir: &str, args: &[&str]) -> Value {
    let mut all = args.to_vec();
    all.push("--json");
    at(place, dir, &all).exits(0).json()
}

fn repo(place: &Place) {
    fs::create_dir_all(place.path("repo/docs")).unwrap();
    fs::create_dir_all(place.path("repo/node_modules/x")).unwrap();
    place.file("repo/README.md", "# Dự án\n");
    place.file("repo/docs/api.yaml", SPEC);
    place.file("repo/node_modules/x/openapi.yaml", SPEC);
    place.file("repo/docker-compose.yaml", "services: {}\n");
}

#[test]
fn init_sets_up_a_repo_once_and_takes_its_spec() {
    let place = Place::new();
    repo(&place);
    let seen = ok(&place, "repo", &["init", "--dry-run", "--agent-note"]);
    assert_eq!(seen["created"], true);
    assert!(seen["spec"].as_str().unwrap().ends_with("docs/api.yaml"));
    assert!(!place.path("repo/s1post").exists());

    // Without a terminal nothing is asked, and no instructions are written unprompted.
    let made = ok(&place, "repo", &["init"]);
    assert!(made["workspace"].as_str().unwrap().ends_with("repo/s1post"));
    assert_eq!(made["imported"][0]["name"], "Kho hàng");
    assert!(!place.path("repo/AGENTS.md").exists());

    let again = ok(&place, "repo", &["init", "--agent-note"]);
    assert_eq!(
        (
            again["created"].as_bool(),
            again["imported"].as_array().unwrap().len()
        ),
        (Some(false), 0)
    );
    ok(&place, "repo", &["init", "--agent-note"]);
    let note = place.read("repo/AGENTS.md");
    assert_eq!(note.matches("## Project API").count(), 1);
    assert!(note.contains("`s1post/`"), "{note}");

    // From anywhere inside the project the same workspace is found.
    let listed = ok(&place, "repo/docs", &["request", "list"]);
    assert_eq!(listed.as_array().unwrap().len(), 1);
    let status = ok(&place, "repo", &["status"]);
    assert_eq!(status["initialized"], true);
    assert_eq!(status["workspace"]["counts"]["requests"], 1);
    assert_eq!(status["agentNotes"].as_array().unwrap().len(), 1);
}

#[test]
fn init_asks_which_spec_and_keeps_an_existing_claude_file() {
    let place = Place::new();
    repo(&place);
    place.file(
        "repo/swagger.json",
        json!({"swagger": "2.0", "info": {"title": "Cũ", "version": "1"}, "paths": {}}),
    );
    let ran = at(&place, "repo", &["init", "--json"]).exits(2);
    assert_eq!(ran.json()["error"]["code"], "ambiguous");
    assert!(
        ran.err.contains("docs/api.yaml") && ran.err.contains("swagger.json"),
        "{}",
        ran.err
    );
    assert!(!place.path("repo/s1post").exists());

    place.file("repo/CLAUDE.md", "Luật riêng.\n");
    ok(
        &place,
        "repo",
        &["init", "--no-spec", "--yes", "--name", "Cửa hàng 🛒"],
    );
    let note = place.read("repo/CLAUDE.md");
    assert!(note.starts_with("Luật riêng.\n\n<!-- s1post:"), "{note}");
    assert!(!place.path("repo/AGENTS.md").exists());

    // An empty folder becomes the workspace itself.
    fs::create_dir(place.path("trống")).unwrap();
    let made = ok(&place, "trống", &["init"]);
    assert!(made["workspace"].as_str().unwrap().ends_with("trống"));
    let status = ok(&place, ".", &["status"]);
    assert_eq!(status["initialized"], false);
    at(&place, ".", &["status", "không-có"]).exits(2);
}

#[test]
fn a_workspace_is_created_listed_looked_at_and_deleted() {
    let place = Place::new();
    ok(
        &place,
        ".",
        &["workspace", "create", "w1", "--name", "Cửa hàng 🛒"],
    );
    at(&place, ".", &["workspace", "create", "w1"]).exits(2);
    // The app had no data when the first one was created, so add it to the list.
    assert_eq!(
        ok(&place, ".", &["workspace", "add", "w1"])["alreadyAdded"],
        false
    );
    assert_eq!(
        ok(&place, ".", &["workspace", "add", "w1"])["alreadyAdded"],
        true
    );
    ok(&place, ".", &["workspace", "create", "w2"]);
    let listed = ok(&place, "w1", &["workspace", "list"]);
    let names: Vec<_> = listed
        .as_array()
        .unwrap()
        .iter()
        .map(|one| (one["name"].clone(), one["current"].clone()))
        .collect();
    assert_eq!(
        names,
        [
            (json!("w2"), json!(false)),
            (json!("Cửa hàng 🛒"), json!(true))
        ]
    );
    assert_eq!(
        ok(&place, ".", &["workspace", "list", "--filter", "cua"])
            .as_array()
            .unwrap()
            .len(),
        0
    );
    assert_eq!(
        ok(&place, ".", &["workspace", "list", "--filter", "cửa"])
            .as_array()
            .unwrap()
            .len(),
        1
    );

    // The workspace name works with every command, from anywhere.
    ok(
        &place,
        ".",
        &["collection", "create", "Đơn", "--workspace", "Cửa hàng 🛒"],
    );
    ok(
        &place,
        "w1",
        &[
            "request",
            "create",
            "Đơn",
            "Xem",
            "--url",
            "https://api.test/don",
        ],
    );
    // A password someone typed into the file.
    let file = "w1/collections/don/xem.yaml";
    let typed = place.read(file).replace("https://", "https://an:mk9x8y7z@");
    place.file(file, typed);
    ok(
        &place,
        "w1",
        &["env", "create", "Thử", "base=https://thu.test"],
    );
    let got = ok(&place, ".", &["workspace", "get", "Cửa hàng 🛒"]);
    assert_eq!(
        (
            got["counts"]["collections"].as_u64(),
            got["counts"]["requests"].as_u64()
        ),
        (Some(1), Some(1))
    );

    let all = at(&place, "w1", &["workspace", "context", "--json"]).exits(0);
    assert!(!all.out.contains("mk9x8y7z"), "{}", all.out);
    let all = all.json();
    assert_eq!(all["sections"]["requests"][0]["path"], "Đơn/Xem");
    assert_eq!(
        all["sections"]["environments"][0]["variables"][0]["name"],
        "base"
    );
    assert_eq!(all["partial"], false);
    let one = ok(
        &place,
        "w1",
        &[
            "workspace",
            "context",
            "--section",
            "requests",
            "--limit",
            "0",
        ],
    );
    assert_eq!(
        (
            one["partial"].as_bool(),
            one["sections"]["requests"].as_array().unwrap().len()
        ),
        (Some(true), 0)
    );
    assert!(one["sections"].get("environments").is_none());

    assert_eq!(
        ok(&place, ".", &["workspace", "forget", "w2"])["alreadyForgotten"],
        false
    );
    assert_eq!(
        ok(&place, ".", &["workspace", "list"])
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert!(place.path("w2/s1post.yaml").is_file());
    at(&place, ".", &["workspace", "forget", "không có"]).exits(2);
    at(&place, ".", &["workspace", "add", "data"]).exits(2);

    place.file("w1/ghi-chu.txt", "của tôi");
    let refused = at(&place, ".", &["workspace", "delete", "w1"]).exits(2);
    assert!(refused.err.contains("--yes"), "{}", refused.err);
    assert!(place.path("w1/s1post.yaml").is_file());
    let gone = ok(&place, ".", &["workspace", "delete", "w1", "--yes"]);
    assert_eq!(gone["folderKept"], true);
    assert!(!place.path("w1/s1post.yaml").exists() && place.path("w1/ghi-chu.txt").is_file());
    assert_eq!(fs::read_dir(place.path("bin")).unwrap().count(), 1);
    assert_eq!(
        ok(&place, ".", &["workspace", "list"])
            .as_array()
            .unwrap()
            .len(),
        0
    );
}

#[test]
fn activity_tells_who_changed_what_from_git() {
    let place = Place::new();
    space::workspace(&place);
    ok(&place, "w", &["collection", "create", "Đơn"]);
    let git = |args: &[&str]| {
        let done = process::Command::new("git")
            .args(["-c", "user.name=An Trần", "-c", "user.email=an@vd.test"])
            .args([
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args)
            .current_dir(place.path("w"))
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .output()
            .unwrap();
        assert!(
            done.status.success(),
            "{}",
            String::from_utf8_lossy(&done.stderr)
        );
    };
    git(&["init", "-q"]);
    git(&["add", "s1post.yaml", "collections"]);
    git(&["commit", "-qm", "thêm đơn"]);
    let all = ok(&place, "w", &["workspace", "activity"]);
    assert_eq!(all[0]["author"], "An Trần");
    assert_eq!(all[0]["title"], "thêm đơn");
    let items = all[0]["items"].to_string();
    assert!(
        items.contains("\"Đơn\"") && items.contains("created"),
        "{items}"
    );
    assert_eq!(
        ok(
            &place,
            "w",
            &["workspace", "activity", "--contributor", "bình"]
        ),
        json!([])
    );
    let shown = at(&place, "w", &["workspace", "activity"]).exits(0);
    assert!(shown.out.contains("added Đơn"), "{}", shown.out);
}

#[test]
fn activity_includes_what_the_app_kept_on_this_machine() {
    let place = Place::new();
    space::workspace(&place);
    let data = place.path("data");
    fs::create_dir_all(&data).unwrap();
    let db = Db::open_beside(&data.join(DATABASE), Arc::new(FileKey(data.join("key")))).unwrap();
    let workspace = Workspace::read_manifest(&place.path("w")).unwrap().id;
    let version = |name: &str, action, text: &str| ItemVersion {
        item: "a".to_owned(),
        kind: "request".to_owned(),
        name: name.to_owned(),
        parent: None,
        action,
        text: text.to_owned(),
    };
    let had = version("Xem", ChangeKind::Baseline, "1");
    db.record_changes(&workspace, &[had], 1_700_000_000_000, 0)
        .unwrap();
    let edited = version("Xem đơn", ChangeKind::Edited, "2");
    db.record_changes(&workspace, &[edited], 1_800_000_000_000, 0)
        .unwrap();

    let all = ok(&place, "w", &["workspace", "activity"]);
    // A version that was already there is not a change.
    assert_eq!(all.as_array().unwrap().len(), 1, "{all}");
    assert_eq!(
        all[0]["items"],
        json!([{"name": "Xem đơn", "action": "edited", "type": "request"}])
    );
    assert_eq!(all[0]["author"], Value::Null);
    let shown = at(&place, "w", &["workspace", "activity"]).exits(0);
    assert!(
        shown.out.contains("this machine") && shown.out.contains("edited Xem đơn"),
        "{}",
        shown.out
    );
}

#[test]
fn what_the_command_line_changes_is_kept_in_the_history_of_this_machine() {
    let place = Place::new();
    space::workspace(&place);
    // With the app on the machine, history lives in its store.
    ok(&place, "w", &["workspace", "add", "."]);
    ok(&place, "w", &["collection", "create", "Cửa hàng"]);
    ok(
        &place,
        "w",
        &[
            "request",
            "create",
            "Cửa hàng",
            "Xem",
            "--url",
            "http://x.test/a",
        ],
    );
    ok(&place, "w", &["request", "update", "Xem", "-X", "PUT"]);
    ok(&place, "w", &["request", "delete", "Xem", "--yes"]);

    let all = ok(&place, "w", &["workspace", "activity"]);
    let seen: Vec<(String, String)> = all
        .as_array()
        .unwrap()
        .iter()
        .map(|change| {
            let item = &change["items"][0];
            (
                item["action"].as_str().unwrap().to_owned(),
                item["name"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    let pair = |action: &str, name: &str| (action.to_owned(), name.to_owned());
    assert_eq!(
        seen,
        [
            pair("removed", "Xem"),
            pair("edited", "Xem"),
            pair("created", "Xem"),
            pair("created", "Cửa hàng"),
        ]
    );
    // The version before the edit is kept so the app can restore it.
    let db = Db::open_beside(
        &place.path("data").join(DATABASE),
        Arc::new(FileKey(place.path("key"))),
    )
    .unwrap();
    let workspace = Workspace::read_manifest(&place.path("w")).unwrap().id;
    let rows = db.changes(&workspace).unwrap();
    let before = rows
        .iter()
        .rfind(|row| row.name == "Xem" && row.action == ChangeKind::Created)
        .unwrap();
    let text = db.change_text(&workspace, before.id).unwrap().unwrap();
    assert!(text.contains("method: GET"), "{text}");
}

#[test]
fn every_command_finds_the_workspace_that_init_made_in_the_repo() {
    let place = Place::new();
    repo(&place);
    ok(&place, "repo", &["init", "--no-spec"]);
    place.file("repo/khach.csv", "ten\nAn\n");
    let made = at(
        &place,
        "repo",
        &["dataset", "create", "--name", "Khách", "--json"],
    )
    .exits(0);
    assert!(made.out.contains("s1post/datasets"), "{}", made.out);
    let listed = at(&place, "repo", &["dataset", "list", "--json"]).exits(0);
    assert!(listed.out.contains("Khách"), "{}", listed.out);
    let found = ok(&place, "repo", &["search", "khách"]);
    assert_eq!(found["total"], 1);
    // A mock called by name is also looked up in that workspace.
    let mock = at(&place, "repo", &["mock", "run", "không có"]).exits(2);
    assert!(!mock.err.contains("inside its workspace"), "{}", mock.err);
}

#[test]
fn activity_can_be_narrowed_by_type_and_written_for_reading_or_pasting() {
    let place = Place::new();
    space::workspace(&place);
    ok(&place, "w", &["workspace", "add", "."]);
    ok(&place, "w", &["collection", "create", "Cửa hàng"]);
    ok(&place, "w", &["request", "create", "Cửa hàng", "Xem"]);
    ok(&place, "w", &["env", "create", "Thử"]);

    let only = ok(
        &place,
        "w",
        &["workspace", "activity", "--type", "environment"],
    );
    assert_eq!(only.as_array().unwrap().len(), 1, "{only}");
    assert_eq!(
        only[0]["items"][0],
        json!({"name": "Thử", "action": "created", "type": "environment"})
    );

    let shown = at(&place, "w", &["workspace", "activity", "--markdown"])
        .exits(0)
        .out;
    assert!(shown.starts_with("## "), "{shown}");
    assert!(
        shown.contains("- ") && shown.contains("added request `Xem`"),
        "{shown}"
    );

    let brief = ok(
        &place,
        "w",
        &["workspace", "activity", "--brief", "--type", "request"],
    );
    assert_eq!(brief[0]["items"], Value::Null);
    assert_eq!(brief[0]["counts"], json!({"created": 1}));
    let brief = at(&place, "w", &["workspace", "activity", "--brief"])
        .exits(0)
        .out;
    assert!(
        brief.contains("added 1") && !brief.contains("Xem"),
        "{brief}"
    );
}

#[test]
fn a_new_workspace_can_be_described_and_its_specifications_are_listed() {
    let place = Place::new();
    ok(
        &place,
        ".",
        &[
            "workspace",
            "create",
            "kho",
            "--name",
            "Kho",
            "--summary",
            "API của kho 📦",
        ],
    );
    let got = ok(&place, "kho", &["workspace", "get"]);
    assert_eq!(got["description"], "API của kho 📦");
    fs::write(
        place.path("kho/api.yaml"),
        "openapi: 3.0.0\ninfo: {title: Hàng, version: '1'}\npaths:\n  /a:\n    get: {responses: {}}\n",
    )
    .unwrap();
    let context = ok(
        &place,
        "kho",
        &["workspace", "context", "--section", "specs"],
    );
    assert_eq!(
        context["sections"]["specs"],
        json!([{"name": "Hàng", "file": "api.yaml", "format": "openapi"}])
    );
}

#[test]
fn init_makes_nothing_when_the_specification_cannot_be_read() {
    let place = Place::new();
    fs::create_dir_all(place.path("repo/docs")).unwrap();
    place.file(
        "repo/docs/events.yaml",
        "asyncapi: 3.0.0\ninfo: {title: Sự kiện, version: '1'}\nchannels: {}\n",
    );
    let ran = at(
        &place,
        "repo",
        &["init", "--spec", "docs/events.yaml", "--no-agent-note"],
    )
    .exits(2);
    assert!(
        ran.err.contains("nothing was created") && ran.err.contains("events.yaml"),
        "{}",
        ran.err
    );
    assert!(!place.path("repo/s1post").exists());
    at(
        &place,
        "repo",
        &["init", "--spec", "docs/events.yaml", "--dry-run"],
    )
    .exits(2);

    // It does not count as an importable description, but it is reported as seen.
    let ran = at(&place, "repo", &["init", "--no-agent-note"]).exits(0);
    assert!(
        ran.err.contains("AsyncAPI") && ran.err.contains("events.yaml"),
        "{}",
        ran.err
    );
    assert!(place.path("repo/s1post/s1post.yaml").exists());
}

/// The scratch space is a workspace the app keeps in its data folder. It is not listed and cannot be deleted.
#[test]
fn the_scratch_pad_of_the_app_is_left_to_the_app() {
    let place = Place::new();
    space::workspace(&place);
    ok(&place, "w", &["workspace", "add", "."]);
    let root = place.path("data/scratch/0f0e");
    let mut files = Workspace::create(&root, "Khu nháp").unwrap();
    space::environment(&mut files, "Nháp riêng", vec![]);
    let data = place.path("data");
    let db = Db::open_beside(&data.join(DATABASE), Arc::new(FileKey(data.join("key")))).unwrap();
    let manifest = files.manifest().id.clone();
    db.remember_workspace(&manifest, &manifest, &root.to_string_lossy(), "Khu nháp")
        .unwrap();

    let listed = ok(&place, "w", &["workspace", "list", "--all"]);
    assert!(!listed.to_string().contains("nháp"), "{listed}");
    let found = ok(&place, "w", &["search", "Nháp", "--all-workspaces"]);
    assert_eq!(found["total"], 0, "{found}");
    for command in [
        &["workspace", "delete", "Khu nháp", "--yes"][..],
        &["workspace", "forget", "Khu nháp"],
    ] {
        at(&place, "w", command).exits(2);
    }
    let path = root.to_string_lossy();
    let refused = at(&place, "w", &["workspace", "delete", &path, "--yes"]).exits(2);
    assert!(refused.err.contains("scratch space"), "{}", refused.err);
    assert!(root.join("s1post.yaml").exists());
}

#[test]
fn a_workspace_made_again_in_the_same_folder_is_listed_once() {
    let place = Place::new();
    for _ in 0..2 {
        let _ = fs::remove_dir_all(place.path("lại"));
        ok(&place, ".", &["init", "lại", "--name", "Lại"]);
        ok(&place, ".", &["workspace", "add", "lại"]);
    }
    let listed = ok(&place, ".", &["workspace", "list"]);
    assert_eq!(listed.as_array().unwrap().len(), 1, "{listed}");
    ok(&place, ".", &["collection", "list", "--workspace", "Lại"]);
    ok(&place, ".", &["workspace", "forget", "Lại"]);
    let listed = ok(&place, ".", &["workspace", "list"]);
    assert_eq!(listed, json!([]));
}
