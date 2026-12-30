//! `apivo env` and `apivo globals`.

mod space;
mod support;

use apivo_store::VariableDoc;
use serde_json::json;
use support::{Place, Ran};

fn run(place: &Place, args: &[&str]) -> Ran {
    let mut all = args.to_vec();
    all.extend(["--workspace", "w"]);
    place.apivo(&all)
}

/// Commands run on a machine with the app's data, reading `stdin`.
fn keeping(place: &Place, args: &[&str], stdin: &str) -> Ran {
    let mut command = place.command(args);
    command
        .env("APIVO_DATA", place.path("data"))
        .current_dir(place.path("w"));
    support::feed(command, stdin.as_bytes())
}

fn secret() -> String {
    ["s3cr3t", "-mật-", "8f2a"].concat()
}

#[test]
fn an_environment_is_created_listed_read_and_deleted() {
    let place = Place::new();
    space::workspace(&place);
    let made = run(
        &place,
        &[
            "env",
            "create",
            "Thử nghiệm 🧪",
            "url=http://a/?q=1",
            "--json",
        ],
    )
    .exits(0);
    let id = made.json()["id"].as_str().unwrap().to_owned();
    assert_eq!(made.json()["name"], "Thử nghiệm 🧪");
    assert!(
        made.json()["file"]
            .as_str()
            .unwrap()
            .starts_with("environments/")
    );

    let listed = run(&place, &["env", "list", "--json"]).exits(0).json();
    assert_eq!(listed[0]["id"], id.as_str());
    assert_eq!(listed[0]["variables"], 1);

    let read = run(&place, &["env", "get", "Thử nghiệm 🧪"]).exits(0);
    assert!(
        read.out.contains("url") && read.out.contains("http://a/?q=1"),
        "{}",
        read.out
    );
    let one = run(&place, &["env", "get", &id, "url"]).exits(0);
    assert_eq!(one.out, "http://a/?q=1\n");

    let asked = run(&place, &["env", "delete", "Thử nghiệm 🧪", "--json"]).exits(2);
    assert_eq!(asked.json()["error"]["code"], "usage");
    assert!(asked.err.contains("--yes"), "{}", asked.err);
    run(&place, &["env", "delete", "Thử nghiệm 🧪", "--yes"]).exits(0);
    assert_eq!(
        run(&place, &["env", "list", "--json"]).exits(0).json(),
        json!([])
    );
}

#[test]
fn a_new_environment_takes_a_color_beside_the_flag_that_colors_output() {
    let place = Place::new();
    space::workspace(&place);
    let args = [
        "env",
        "create",
        "Prod",
        "--env-color",
        "red",
        "--color",
        "off",
    ];
    run(&place, &args).exits(0);
    assert!(space::everything(&place).contains("color: red"));
}

#[test]
fn setting_and_unsetting_change_only_what_was_named() {
    let place = Place::new();
    let mut files = space::workspace(&place);
    let mut retries = VariableDoc::new("lần", 3);
    retries.description = "số lần thử".into();
    space::environment(
        &mut files,
        "Prod",
        vec![retries, VariableDoc::new("url", "a")],
    );
    let file = place.path("w/environments/prod.yaml");
    let before = std::fs::read_to_string(&file).unwrap();

    run(&place, &["env", "set", "Prod", "lần=3"]).exits(0);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), before);

    run(
        &place,
        &["env", "set", "Prod", "url=https://b", "mới=Chào bạn"],
    )
    .exits(0);
    let read = run(&place, &["env", "get", "Prod", "--json"])
        .exits(0)
        .json();
    assert_eq!(read["variables"][0]["value"], 3);
    assert_eq!(read["variables"][1]["value"], "https://b");
    assert_eq!(read["variables"][2]["value"], "Chào bạn");

    run(&place, &["env", "unset", "Prod", "mới", "lần"]).exits(0);
    let read = run(&place, &["env", "get", "Prod", "--json"])
        .exits(0)
        .json();
    assert_eq!(read["variables"].as_array().unwrap().len(), 1);
    let missing = run(
        &place,
        &["env", "unset", "Prod", "url", "không-có", "--json"],
    )
    .exits(2);
    assert_eq!(missing.json()["error"]["code"], "not_found");
    assert_eq!(
        run(&place, &["env", "get", "Prod", "url"]).exits(0).out,
        "https://b\n"
    );
}

#[test]
fn wrong_names_and_twins_say_what_to_do() {
    let place = Place::new();
    let mut files = space::workspace(&place);
    let one = space::environment(&mut files, "Giống", vec![]);
    let two = space::environment(&mut files, "Giống", vec![]);

    let many = run(&place, &["env", "get", "Giống", "--json"]).exits(2);
    let error = &many.json()["error"];
    assert_eq!(error["code"], "ambiguous");
    assert_eq!(error["matches"].as_array().unwrap().len(), 2);
    assert!(
        many.err.contains(&one) && many.err.contains(&two),
        "{}",
        many.err
    );

    let taken = run(&place, &["env", "create", "giống", "--json"]).exits(2);
    assert_eq!(taken.json()["error"]["code"], "conflict");
    let near = run(&place, &["env", "get", "Giốn"]).exits(2);
    assert!(near.err.contains("did you mean: Giống"), "{}", near.err);

    let outside = place.apivo(&["env", "list", "--json"]).exits(2);
    assert_eq!(outside.json()["error"]["code"], "not_found");
    let typed = place.apivo(&["env", "lits", "--json"]).exits(2);
    assert_eq!(typed.json()["error"]["code"], "usage");
    assert!(typed.err.contains("list"), "{}", typed.err);
}

#[test]
fn a_secret_value_never_reaches_a_file_or_the_screen() {
    let place = Place::new();
    let mut files = space::workspace(&place);
    space::environment(&mut files, "Prod", vec![VariableDoc::new("token", "cũ")]);
    let value = secret();

    let typed = keeping(
        &place,
        &["env", "set", "Prod", &format!("token={value}"), "--secret"],
        "",
    )
    .exits(2);
    assert!(!typed.err.contains(&value), "{}", typed.err);
    let set = keeping(
        &place,
        &["env", "set", "Prod", "token", "--secret", "--json"],
        &format!("{value}\n"),
    )
    .exits(0);
    assert!(!set.out.contains(&value) && !set.err.contains(&value));

    let read = keeping(&place, &["env", "get", "Prod", "--json"], "")
        .exits(0)
        .json();
    assert_eq!(
        read["variables"][0],
        json!({
            "name": "token", "value": null, "secret": true, "hasValue": true,
            "enabled": true, "local": false, "description": "",
        })
    );
    let shown = keeping(&place, &["env", "get", "Prod", "token"], "").exits(2);
    assert!(!shown.out.contains(&value) && !shown.err.contains(&value));
    let plain = keeping(
        &place,
        &["env", "set", "Prod", &format!("token={value}")],
        "",
    )
    .exits(2);
    assert!(plain.err.contains("--secret"), "{}", plain.err);

    let data = place.path("data/apivo.db");
    let stored = std::fs::read(data).unwrap();
    assert!(!String::from_utf8_lossy(&stored).contains(&value));
    let text = space::everything(&place);
    assert!(!text.contains(&value) && !text.contains("cũ"), "{text}");

    keeping(&place, &["env", "unset", "Prod", "token"], "").exits(0);
}

#[test]
fn a_machine_without_the_app_does_not_quietly_keep_secrets() {
    let place = Place::new();
    let mut files = space::workspace(&place);
    space::environment(&mut files, "CI", vec![]);
    let ran = place.command(&["env", "set", "CI", "token", "--secret", "--workspace", "w"]);
    let ran = support::feed(ran, secret().as_bytes()).exits(2);
    assert!(ran.err.contains("--env-var"), "{}", ran.err);
    assert!(!place.path("Library").exists());
}

#[test]
fn globals_work_like_an_environment() {
    let place = Place::new();
    space::workspace(&place);
    run(&place, &["globals", "set", "vùng=vn", "bản=2"]).exits(0);
    assert_eq!(
        run(&place, &["globals", "get", "vùng"]).exits(0).out,
        "vn\n"
    );
    let all = run(&place, &["globals", "list", "--json"]).exits(0).json();
    assert_eq!(all["variables"].as_array().unwrap().len(), 2);
    run(&place, &["globals", "unset", "bản"]).exits(0);
    let off = run(
        &place,
        &["globals", "set", "vùng=vn", "--disable", "--json"],
    )
    .exits(0);
    assert_eq!(off.json()["set"], json!(["vùng"]));
    let all = run(&place, &["globals", "get", "--json"]).exits(0).json();
    assert_eq!(all["variables"][0]["enabled"], false);
}

#[test]
fn a_value_that_looks_secret_is_written_only_when_told_to() {
    let place = Place::new();
    let mut files = space::workspace(&place);
    space::environment(&mut files, "Prod", vec![]);
    let value = secret();
    for args in [
        vec!["env", "set", "Prod"],
        vec!["globals", "set"],
        vec!["env", "create", "Khác"],
    ] {
        let pair = format!("api_key={value}");
        let mut all = args.clone();
        all.push(&pair);
        let refused = run(&place, &all).exits(2);
        assert!(refused.err.contains("--secret"), "{}", refused.err);
        assert!(refused.err.contains("--plain"), "{}", refused.err);
        assert!(!refused.err.contains(&value), "{}", refused.err);
        assert!(!space::everything(&place).contains(&value));
    }
    run(
        &place,
        &["env", "set", "Prod", &format!("api_key={value}"), "--plain"],
    )
    .exits(0);
    assert!(space::everything(&place).contains(&value));
}

#[test]
fn creating_again_with_force_replaces_the_old_one() {
    let place = Place::new();
    space::workspace(&place);
    let keep = |args: &[&str], stdin: &str| keeping(&place, args, stdin).exits(0);
    keep(&["env", "create", "CI", "url=a", "cu=1"], "");
    keep(&["env", "set", "CI", "pw", "--secret"], &secret());
    let before = keep(&["env", "get", "CI", "--json"], "").json()["id"].clone();
    keeping(&place, &["env", "create", "CI", "url=b"], "").exits(2);
    keep(&["env", "create", "CI", "url=b", "--force"], "");
    let after = keep(&["env", "get", "CI", "--json"], "").json();
    // Keep the ID so the environment selected in the app, and links to it, stay valid.
    assert_eq!(after["id"], before);
    let names: Vec<&str> = after["variables"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["url"]);
    // The secret of a removed variable must not linger for a later variable of the same name to pick up.
    keep(&["env", "set", "CI", "pw="], "");
    let got = keep(&["env", "get", "CI", "pw"], "");
    assert!(!got.out.contains(&secret()), "{}", got.out);

    keep(&["collection", "create", "Kho"], "");
    keep(&["request", "create", "Kho", "Xem"], "");
    let made = keep(&["collection", "create", "Kho", "--force", "--json"], "");
    let list = keep(&["collection", "list", "--json"], "").json();
    assert_eq!(list.as_array().unwrap().len(), 1, "{list}");
    assert_eq!(list[0]["id"], made.json()["id"]);
    assert_eq!(
        keep(&["request", "list", "--json"], "").json(),
        serde_json::json!([])
    );
    // The old version can be recovered.
    assert!(made.err.contains("trash"), "{}", made.err);
}

#[test]
fn a_vault_item_is_used_instead_of_the_value_kept_before() {
    let place = Place::new();
    space::workspace(&place);
    let keep = |args: &[&str], stdin: &str| keeping(&place, args, stdin).exits(0);
    keep(&["env", "create", "Prod"], "");
    let has_value = || keep(&["env", "get", "Prod", "pw", "--json"], "").json();
    for args in [
        &["env", "set", "Prod", "pw", "--vault", "mục"][..],
        &["env", "set", "Prod", "pw={{vault:mục}}"],
    ] {
        keep(&["env", "set", "Prod", "pw", "--secret"], &secret());
        assert_eq!(has_value()["value"], json!(null));
        keep(args, "");
        assert_eq!(has_value()["value"], "{{vault:mục}}");
        let db = apivo_local::Db::open(&place.path("data").join(apivo_local::DATABASE)).unwrap();
        let workspace = &db.workspaces().unwrap()[0].id;
        let env = keep(&["env", "get", "Prod", "--json"], "").json()["id"].clone();
        let owner = format!("values/{workspace}/{}", env.as_str().unwrap());
        assert!(!db.has_secret(&owner, "pw").unwrap());
    }
}
