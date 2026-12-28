//! `s1post scan`: finds hardcoded keys before they get into Git.

mod support;

use std::{env, fs, process::Command};

use s1post_local::{DATABASE, Db};
use s1post_scan::Ignores;
use serde_json::{Value, json};
use support::{Place, Ran};

/// Assembled at run time, so the source holds no string that looks like a real key.
fn key() -> String {
    format!("ghp_{}", "q7Rm2Kx9Tb4Wn8Lp3Vd6Hs1Fz5Ja0Ec7Ug2X")
}

fn put(place: &Place, name: &str, text: &str) {
    let path = place.path(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn workspace(value: &str) -> Place {
    let place = Place::new();
    put(&place, "kho/s1post.yaml", "s1post: 1\nid: w1\nname: Kho\n");
    put(
        &place,
        "kho/collections/shop/collection.yaml",
        "id: c1\nname: Shop\n",
    );
    put(
        &place,
        "kho/collections/shop/don.yaml",
        &format!(
            "id: r1\nname: Đơn\norder: 1\nmethod: GET\nurl: https://a.test/\nheaders:\n  - name: Authorization\n    value: {value}\n"
        ),
    );
    place
}

fn assert_hidden(ran: &Ran, secret: &str) {
    let shown = ran.out.clone() + &ran.err;
    assert!(!shown.contains(secret), "{shown}");
}

#[test]
fn a_key_in_a_workspace_is_reported_masked_with_its_file_and_line() {
    let place = workspace(&format!("Bearer {}", key()));
    let ran = place.s1post(&["scan", "kho"]).exits(1);
    assert_hidden(&ran, &key());
    for wanted in ["collections/shop/don.yaml:8", "Authorization", "••••"] {
        assert!(ran.out.contains(wanted), "{wanted}: {}", ran.out);
    }

    let ran = place.s1post(&["scan", "kho", "--json"]).exits(1);
    assert_hidden(&ran, &key());
    let found = &ran.json()["findings"][0];
    assert_eq!(found["file"], "collections/shop/don.yaml");
    assert_eq!(found["line"], 8);
    assert_eq!(found["item"], "r1");
    assert_eq!(found["pointer"], "/headers/0/value");
    assert_eq!(found["field"], "Authorization");
    assert!(found["masked"].as_str().unwrap().contains('•'), "{found}");

    // Naming one item's file also reads it as part of the workspace.
    let ran = place.s1post(&["scan", "kho/collections/shop/don.yaml", "--json"]);
    assert_eq!(ran.exits(1).json()["findings"][0]["item"], "r1");
}

#[test]
fn a_clean_workspace_exits_with_zero() {
    let place = workspace("'{{token}}'");
    let ran = place.s1post(&["scan", "kho"]).exits(0);
    assert!(ran.out.contains("No secrets found"), "{}", ran.out);
    let ran = place.s1post(&["scan", "kho", "--json"]).exits(0);
    assert_eq!(ran.json()["findings"], json!([]));
    assert_eq!(ran.json()["scanned"], 3);
}

#[test]
fn values_marked_as_not_secret_in_the_workspace_are_skipped() {
    let place = workspace(&key());
    let mut ignores = Ignores::new();
    ignores.add(&key(), "r1/headers/0/value", "khóa dùng thử công khai");
    put(&place, "kho/.s1post-scan", &ignores.to_text());
    place.s1post(&["scan", "kho"]).exits(0);

    // A short value is only ignored at the marked place.
    let place = workspace("Zq8!x");
    place.s1post(&["scan", "kho"]).exits(1);
    let mut ignores = Ignores::new();
    ignores.add("Zq8!x", "r1/headers/0/value", "");
    put(&place, "kho/.s1post-scan", &ignores.to_text());
    place.s1post(&["scan", "kho"]).exits(0);

    put(&place, "kho/.s1post-scan", "hỏng");
    let ran = place.s1post(&["scan", "kho"]).exits(2);
    assert!(ran.err.contains(".s1post-scan"), "{}", ran.err);
}

#[test]
fn a_postman_file_or_any_text_file_can_be_scanned_on_its_own() {
    let place = Place::new();
    let auth = json!({"type": "bearer", "bearer": [{"key": "token", "value": key()}]});
    let request = json!({"method": "GET", "url": "https://a.test/", "auth": auth});
    place.file(
        "shop.postman_collection.json",
        json!({"info": {"name": "C"}, "item": [{"name": "Đơn", "request": request}]}),
    );
    let ran = place.s1post(&["scan", "shop.postman_collection.json", "--json"]);
    let found: Value = ran.exits(1).json();
    assert_eq!(found["findings"].as_array().unwrap().len(), 1);
    assert_eq!(found["findings"][0]["field"], "token");

    put(
        &place,
        ".env",
        &format!("# cấu hình\nAPI_TOKEN={}\n", key()),
    );
    let ran = place.s1post(&["scan", ".env"]).exits(1);
    assert!(ran.out.contains(".env:2"), "{}", ran.out);
    assert_hidden(&ran, &key());
    // With nothing named, scan the current folder, hidden files included.
    let ran = place.s1post(&["scan", "--json"]).exits(1);
    assert_eq!(ran.json()["findings"].as_array().unwrap().len(), 2);
}

#[test]
fn files_that_git_ignores_are_left_alone() {
    let place = workspace("'{{token}}'");
    put(&place, "kho/.gitignore", ".env\n");
    put(&place, "kho/.env", &format!("API_TOKEN={}\n", key()));
    let run = |args: &[&str]| {
        let mut command = place.command(args);
        command.env("PATH", env::var_os("PATH").unwrap_or_default());
        Ran::from(command.output().unwrap())
    };
    run(&["scan", "kho"]).exits(1);
    let init = Command::new("git")
        .args(["init", "--quiet"])
        .current_dir(place.path("kho"))
        .status();
    assert!(init.unwrap().success());
    run(&["scan", "kho"]).exits(0);
}

#[test]
fn a_wrong_command_or_a_missing_place_exits_with_two() {
    let place = Place::new();
    let ran = place.s1post(&["scan", "không-có"]).exits(2);
    assert!(ran.err.contains("không-có"), "{}", ran.err);
    place.s1post(&["scan", "--sai"]).exits(2);
}

#[test]
fn patterns_written_in_the_app_on_this_machine_are_used_too() {
    let place = Place::new();
    put(&place, "ghi-chu.txt", "mã nội bộ ACME-12345678\n");
    let data = place.path("du-lieu");
    let run = || {
        let mut command = place.command(&["scan", "ghi-chu.txt"]);
        command.env("S1POST_DATA", &data);
        Ran::from(command.output().unwrap())
    };
    run().exits(0);

    fs::create_dir_all(&data).unwrap();
    let db = Db::open(&data.join(DATABASE)).unwrap();
    let pattern =
        json!([{"id": "1", "name": "Mã ACME", "regex": "ACME-[0-9]{8}", "enabled": true}]);
    db.set_state("", "scanPatterns", Some(&pattern)).unwrap();
    drop(db);
    let ran = run().exits(1);
    assert!(ran.out.contains("Mã ACME"), "{}", ran.out);
}

#[test]
fn a_key_left_in_a_comment_of_a_dataset_is_reported() {
    let place = Place::new();
    put(&place, "kho/s1post.yaml", "s1post: 1\nid: w1\nname: Kho\n");
    let text = format!(
        "id: d1\nname: Khách\n# khóa cũ {}\nviews:\n  - id: v1\n    name: thử\n    query: |\n      # {} \n      SELECT 1\n",
        key(),
        key().replace("q7", "z8"),
    );
    put(&place, "kho/datasets/khach.yaml", &text);

    let ran = place.s1post(&["scan", "kho", "--json"]).exits(1);

    assert_hidden(&ran, &key());
    let found = ran.json()["findings"].clone();
    let at: Vec<_> = found
        .as_array()
        .unwrap()
        .iter()
        .map(|one| (one["line"].clone(), one["pointer"].clone()))
        .collect();
    assert_eq!(
        at,
        [(json!(8), json!("/views/0/query")), (json!(3), json!(""))]
    );
}

#[test]
fn a_header_preset_is_read_by_the_names_of_its_headers() {
    let place = Place::new();
    put(
        &place,
        "kho/s1post.yaml",
        "s1post: 1\nid: w1\nname: Kho\nheaderPresets:\n  - id: p1\n    name: Kênh web\n    headers:\n      - name: X-Api-Key\n        value: Ong-Vang_91x\n",
    );

    let ran = place.s1post(&["scan", "kho", "--json"]).exits(1);

    assert_hidden(&ran, "Ong-Vang_91x");
    let found = &ran.json()["findings"][0];
    assert_eq!(
        (&found["file"], &found["line"], &found["field"]),
        (&json!("s1post.yaml"), &json!(9), &json!("X-Api-Key"))
    );
}

/// The mock replies with this `default.js` file.
fn code_mock(place: &Place, code: &str) {
    put(
        place,
        "kho/mocks/gia/mock.yaml",
        "id: m1\nname: Giả\nport: 4501\nanswers: code\nscenarios:\n  - name: default\n    default: true\n",
    );
    put(place, "kho/mocks/gia/default.js", code);
}

#[test]
fn a_key_in_the_code_of_a_mock_is_named_like_in_the_app() {
    let place = workspace("'{{token}}'");
    code_mock(&place, &format!("// một\nconst khoa = '{}';\n", key()));
    let ran = place.s1post(&["scan", "kho", "--json"]).exits(1);
    assert_hidden(&ran, &key());
    let found = &ran.json()["findings"][0];
    assert_eq!(found["file"], "mocks/gia/default.js");
    assert_eq!(found["line"], 2);
    assert_eq!(found["item"], "m1");
    assert_eq!(found["pointer"], "/scenarios/0/code");
}

#[test]
fn a_short_value_ignored_in_the_code_of_a_mock_is_not_reported_again() {
    let place = workspace("'{{token}}'");
    let short = "Xk9mQ2v";
    code_mock(&place, &format!("const password = '{short}';\n"));
    place.s1post(&["scan", "kho"]).exits(1);
    let mut ignores = Ignores::new();
    ignores.add(short, "m1/scenarios/0/code", "mẫu");
    put(&place, "kho/.s1post-scan", &ignores.to_text());
    place.s1post(&["scan", "kho"]).exits(0);
}
