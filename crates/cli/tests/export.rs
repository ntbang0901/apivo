//! `s1post export` and `s1post convert`.

mod space;
mod support;

use std::fs;

use serde_json::{Value, json};
use support::{Place, Ran};

fn token() -> String {
    ["s3cr3t", "-mật-", "8f2a"].concat()
}

/// Commands run in the workspace, on a machine that has the app's data.
fn kept(place: &Place, args: &[&str]) -> Ran {
    let mut command = place.command(args);
    command
        .env("S1POST_DATA", place.path("data"))
        .current_dir(place.path("w"));
    support::feed(command, b"")
}

fn shop() -> Value {
    json!({
        "info": {
            "name": "Cửa hàng 🛒",
            "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"
        },
        "variable": [
            {"key": "token", "value": token(), "type": "secret"},
            {"key": "base", "value": "https://api.test"}
        ],
        "item": [{
            "name": "Đơn",
            "item": [{
                "name": "Tạo đơn",
                "request": {
                    "method": "POST",
                    "url": "{{base}}/don",
                    "header": [{"key": "X-Kênh", "value": "web"}],
                    "body": {"mode": "raw", "raw": "{\"số\": 9007199254740993}"}
                }
            }]
        }]
    })
}

/// A workspace that has imported `shop`.
fn imported(place: &Place) {
    space::workspace(place);
    place.file("shop.json", shop());
    kept(place, &["import", "../shop.json"]).exits(0);
}

#[test]
fn a_collection_goes_back_to_postman_without_its_secret() {
    let place = Place::new();
    imported(&place);
    let ran = kept(
        &place,
        &["export", "Cửa hàng 🛒", "-o", "../ra.json", "--json"],
    )
    .exits(0);
    assert_eq!(
        ran.json()["secretsLeftOut"][0]["variables"],
        json!(["token"])
    );

    let out = place.read_json("ra.json");
    let before = shop();
    let request = &out["item"][0]["item"][0]["request"];
    let was = &before["item"][0]["item"][0]["request"];
    assert_eq!(request["method"], was["method"]);
    assert_eq!(request["url"]["raw"], was["url"]);
    assert_eq!(request["body"]["raw"], was["body"]["raw"]);
    assert_eq!(request["header"][0]["key"], "X-Kênh");
    assert!(!place.read("ra.json").contains(&token()));
    assert!(!ran.out.contains(&token()) && !ran.err.contains(&token()));

    // On stdout there is only the file content; messages go to stderr.
    let piped = kept(&place, &["export", "Cửa hàng 🛒"]).exits(0);
    assert_eq!(piped.json()["info"]["name"], "Cửa hàng 🛒");
    assert!(piped.err.contains("1 secret variable"), "{}", piped.err);
}

#[test]
fn a_file_is_not_replaced_without_force_and_many_files_need_a_folder() {
    let place = Place::new();
    imported(&place);
    kept(&place, &["env", "create", "Thử", "base=https://thu.test"]).exits(0);
    let several = kept(&place, &["export", "Cửa hàng 🛒", "Thử"]).exits(2);
    assert!(several.err.contains("-o <FOLDER>"), "{}", several.err);

    kept(&place, &["export", "Cửa hàng 🛒", "Thử", "-o", "../ra"]).exits(0);
    assert_eq!(std::fs::read_dir(place.path("ra")).unwrap().count(), 2);
    let again = kept(
        &place,
        &["export", "Cửa hàng 🛒", "Thử", "-o", "../ra", "--json"],
    )
    .exits(2);
    assert_eq!(again.json()["error"]["code"], "refused");
    kept(
        &place,
        &["export", "Cửa hàng 🛒", "Thử", "-o", "../ra", "--force"],
    )
    .exits(0);

    kept(
        &place,
        &["export", "--format", "s1post", "--zip", "-o", "../lưu.zip"],
    )
    .exits(0);
    assert!(place.path("lưu.zip").is_file());

    let unknown = kept(&place, &["export", "--format", "xml"]).exits(2);
    assert!(unknown.err.contains("postman"), "{}", unknown.err);
    let missing = kept(&place, &["export", "Không có", "--json"]).exits(2);
    assert_eq!(missing.json()["error"]["code"], "not_found");
}

#[test]
fn a_password_typed_into_a_request_is_pointed_at_but_not_printed() {
    let place = Place::new();
    space::workspace(&place);
    let typed = token();
    let mut one = shop();
    one["item"][0]["item"][0]["request"]["header"] =
        json!([{"key": "Authorization", "value": format!("Bearer {typed}")}]);
    place.file("shop.json", one);
    kept(&place, &["import", "../shop.json"]).exits(0);
    let ran = kept(&place, &["export", "-o", "../ra.json", "--json"]).exits(0);
    let found = ran.json()["plainSecrets"].to_string();
    // On import the header token became a secret variable, so nothing is hardcoded.
    assert!(!found.contains(&typed) && !ran.err.contains(&typed));

    kept(
        &place,
        &[
            "request",
            "update",
            "Tạo đơn",
            "--body",
            "{\"password\": \"a1b2c3d4e5f6\"}",
        ],
    )
    .exits(0);
    let ran = kept(&place, &["export", "-o", "../ra2.json", "--force"]).exits(0);
    assert!(
        ran.err.contains("Cửa hàng 🛒 / Đơn / Tạo đơn: body"),
        "{}",
        ran.err
    );
    assert!(!ran.err.contains("a1b2c3d4e5f6"), "{}", ran.err);
}

#[test]
fn a_file_is_converted_without_a_workspace() {
    let place = Place::new();
    place.file(
        "api.yaml",
        "openapi: 3.0.0\ninfo: {title: Kho hàng, version: '1'}\npaths:\n  /hang:\n    get:\n      summary: Liệt kê hàng\n      responses: {'200': {description: ok}}\n",
    );
    let ran = place.s1post(&["convert", "api.yaml"]).exits(0);
    assert_eq!(ran.json()["info"]["name"], "Kho hàng");
    assert!(ran.out.contains("Liệt kê hàng"), "{}", ran.out);

    let curl = "curl https://api.test/a -H 'X-Kênh: web'";
    let ran = place
        .s1post_reading(&["convert", "-", "--format", "curl"], curl.as_bytes())
        .exits(0);
    assert_eq!(ran.json()["item"][0]["request"]["method"], "GET");

    let environment = json!({
        "name": "Thật",
        "_postman_variable_scope": "environment",
        "values": [{"key": "apiKey", "value": token(), "type": "secret", "enabled": true}]
    });
    place.file("e.json", environment);
    let ran = place
        .s1post(&["convert", "e.json", "-o", "ra.json"])
        .exits(0);
    assert!(!place.read("ra.json").contains(&token()));
    assert!(ran.err.contains("1 secret variable"), "{}", ran.err);

    place.file("hỏng.json", "{");
    place.s1post(&["convert", "hỏng.json"]).exits(2);
}

#[test]
fn the_own_format_is_a_folder_that_can_be_imported_again() {
    let place = Place::new();
    imported(&place);
    // Standing in the workspace, where the file name about to be written already exists.
    kept(&place, &["export", "--format", "s1post", "-o", "../ra"]).exits(0);
    let mut names = vec![];
    let mut folders = vec![place.path("ra")];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            names.push(path.file_name().unwrap().to_string_lossy().into_owned());
            if path.is_dir() {
                folders.push(path);
            }
        }
    }
    assert!(
        names.iter().any(|name| name.ends_with(".yaml")),
        "{names:?}"
    );
    assert!(!names.iter().any(|name| name.contains("-2")), "{names:?}");
    let again = kept(&place, &["import", "../ra", "--dry-run", "--json"]).exits(0);
    let found = again.json()["files"][0]["collections"][0]["name"].clone();
    assert_eq!(found, "Cửa hàng 🛒");

    kept(&place, &["export", "--format", "s1post", "-o", "../ra.zip"]).exits(0);
    assert!(fs::read(place.path("ra.zip")).unwrap().starts_with(b"PK"));
}
