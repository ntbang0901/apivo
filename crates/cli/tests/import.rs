//! `s1post import`.

mod space;
mod support;

use serde_json::{Value, json};
use support::{Place, Ran};

fn token() -> String {
    ["s3cr3t", "-mật-", "8f2a"].concat()
}

fn postman(place: &Place) {
    let collection = json!({
        "info": {
            "name": "Cửa hàng 🛒",
            "_postman_id": "6f0c2a57-0c55-4a53-9a8e-9a4a3f1f8f11",
            "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"
        },
        "auth": {"type": "bearer", "bearer": [{"key": "token", "value": "{{token}}"}]},
        "variable": [{"key": "token", "value": token(), "type": "secret"}],
        "item": [{
            "name": "Đơn",
            "item": [{"name": "Xem đơn", "request": {"method": "GET", "url": "https://api.test/don"}}]
        }]
    });
    place.file("shop.json", collection);
}

/// Commands run in the workspace, on a machine that has the app's data.
fn kept(place: &Place, args: &[&str], stdin: &str) -> Ran {
    let mut command = place.command(args);
    command
        .env("S1POST_DATA", place.path("data"))
        .current_dir(place.path("w"));
    support::feed(command, stdin.as_bytes())
}

/// Like `kept`, but on a machine that never opened the app, such as CI.
fn bare(place: &Place, args: &[&str]) -> Ran {
    let mut command = place.command(args);
    command.current_dir(place.path("w"));
    support::feed(command, b"")
}

fn names(report: &Value) -> Vec<String> {
    let items = report["imported"].as_array().unwrap();
    items
        .iter()
        .map(|item| item["name"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn a_postman_collection_is_imported_and_its_token_stays_out_of_the_files() {
    let place = Place::new();
    space::workspace(&place);
    postman(&place);
    let ran = kept(&place, &["import", "../shop.json", "--json"], "").exits(0);
    assert_eq!(names(&ran.json()), ["Cửa hàng 🛒"]);
    assert!(!ran.out.contains(&token()) && !ran.err.contains(&token()));
    assert!(!space::everything(&place).contains(&token()));

    let request = kept(
        &place,
        &["request", "get", "Cửa hàng 🛒/Đơn/Xem đơn", "--json"],
        "",
    );
    assert_eq!(request.exits(0).json()["url"], "https://api.test/don");

    // Importing again adds a copy without overwriting the existing one.
    let again = kept(&place, &["import", "../shop.json", "--json"], "").exits(0);
    assert_ne!(names(&again.json()), ["Cửa hàng 🛒"]);
    let replaced = kept(
        &place,
        &["import", "../shop.json", "--replace", "--json"],
        "",
    )
    .exits(0);
    assert_eq!(names(&replaced.json()), ["Cửa hàng 🛒"]);
    let listed = kept(&place, &["collection", "list", "--json"], "")
        .exits(0)
        .json();
    assert_eq!(listed.as_array().unwrap().len(), 2);
}

#[test]
fn a_machine_without_a_store_writes_no_secret_and_says_what_to_do() {
    let place = Place::new();
    space::workspace(&place);
    postman(&place);
    let before = space::everything(&place);
    let refused = bare(&place, &["import", "../shop.json"]).exits(2);
    assert!(refused.err.contains("--skip-secrets"), "{}", refused.err);
    assert_eq!(space::everything(&place), before);

    let ran = bare(
        &place,
        &["import", "../shop.json", "--skip-secrets", "--json"],
    )
    .exits(0);
    assert_eq!(ran.json()["secretsSkipped"].as_array().unwrap().len(), 1);
    assert!(!space::everything(&place).contains(&token()));
    assert!(!ran.out.contains(&token()) && !ran.err.contains(&token()));
}

#[test]
fn an_openapi_file_goes_into_a_collection_and_a_dry_run_writes_nothing() {
    let place = Place::new();
    space::workspace(&place);
    place.file(
        "api.yaml",
        "openapi: 3.0.0\ninfo: {title: Kho hàng, version: '1'}\npaths:\n  /hang:\n    get:\n      summary: Liệt kê hàng\n      responses: {'200': {description: ok}}\n",
    );
    kept(&place, &["collection", "create", "Chung"], "").exits(0);
    let before = space::everything(&place);
    let seen = kept(
        &place,
        &["import", "../api.yaml", "--dry-run", "--json"],
        "",
    )
    .exits(0);
    assert_eq!(seen.json()["files"][0]["format"], "openapi");
    assert_eq!(seen.json()["files"][0]["collections"][0]["requests"], 1);
    assert_eq!(space::everything(&place), before);

    let ran = kept(&place, &["import", "../api.yaml", "--into", "Chung"], "").exits(0);
    assert!(ran.out.contains("folder Chung/Kho hàng"), "{}", ran.out);
    let listed = kept(&place, &["request", "list", "Chung", "--json"], "").exits(0);
    assert!(listed.out.contains("Liệt kê hàng"), "{}", listed.out);
}

#[test]
fn a_command_typed_in_is_read_from_stdin() {
    let place = Place::new();
    space::workspace(&place);
    let curl = "curl -X PUT 'https://api.test/đơn' -H 'X-Kênh: web' -d '{\"a\":1}'";
    let ran = kept(&place, &["import", "-", "--format", "curl", "--json"], curl).exits(0);
    assert_eq!(names(&ran.json()), ["Imported"]);
    let found = kept(&place, &["search", "api.test", "--json"], "").exits(0);
    assert!(found.out.contains("PUT"), "{}", found.out);
}

#[test]
fn what_cannot_be_read_is_named_with_the_reason() {
    let place = Place::new();
    space::workspace(&place);
    place.file("hỏng.json", "{\"info\": ");
    let ran = kept(&place, &["import", "../hỏng.json", "--json"], "").exits(2);
    assert_eq!(ran.json()["error"]["code"], "failed");
    assert!(ran.err.contains("hỏng.json"), "{}", ran.err);

    let missing = kept(&place, &["import", "../không-có.json"], "").exits(2);
    assert!(missing.err.contains("the file is gone"), "{}", missing.err);

    let format = kept(&place, &["import", "../hỏng.json", "--format", "gì đó"], "").exits(2);
    assert!(format.err.contains("openapi"), "{}", format.err);
}

#[test]
fn a_folder_of_files_reports_what_was_left_out_and_strict_fails_it() {
    let place = Place::new();
    space::workspace(&place);
    std::fs::create_dir(place.path("in")).unwrap();
    postman(&place);
    std::fs::rename(place.path("shop.json"), place.path("in/shop.json")).unwrap();
    place.file("in/ảnh.png", "\u{0}\u{1}");
    let loose = kept(&place, &["import", "../in", "--dry-run", "--json"], "").exits(0);
    assert_eq!(loose.json()["ignored"], json!(["ảnh.png"]));
    kept(&place, &["import", "../in", "--strict"], "").exits(1);
}

#[test]
fn a_link_is_downloaded_and_read() {
    let place = Place::with(json!({
        "/api.json": {
            "status": 200,
            "body": "{\"openapi\": \"3.0.0\", \"info\": {\"title\": \"Từ mạng\", \"version\": \"1\"}, \"paths\": {\"/a\": {\"get\": {\"responses\": {}}}}}"
        }
    }));
    space::workspace(&place);
    let link = place.server.url("/api.json");
    let ran = kept(&place, &["import", &link, "--json"], "").exits(0);
    assert_eq!(names(&ran.json()), ["Từ mạng"]);
}

fn presets(place: &Place) {
    let preset = |name: &str, header: &str, value: &str| json!({"name": name, "headers": [{"key": header, "value": value}]});
    let dump = json!({
        "version": 1,
        "collections": [],
        "environments": [],
        "headerPresets": [
            preset("Kênh", "X-Kênh", "web"),
            preset("Khóa", "X-Api-Key", &token()),
        ]
    });
    place.file("dump.json", dump);
}

#[test]
fn header_presets_are_added_once_and_a_key_among_them_is_pointed_out() {
    let place = Place::new();
    space::workspace(&place);
    presets(&place);
    let before = space::everything(&place);
    let dry = kept(
        &place,
        &["import", "../dump.json", "--dry-run", "--json"],
        "",
    );
    assert_eq!(dry.exits(0).json()["files"][0]["headerPresets"], 2);
    assert_eq!(space::everything(&place), before);

    let ran = kept(&place, &["import", "../dump.json"], "").exits(0);
    assert!(ran.out.contains("2 header presets"), "{}", ran.out);
    assert!(ran.err.contains("header preset Khóa"), "{}", ran.err);
    assert!(ran.err.contains("X-Api-Key"), "{}", ran.err);
    assert!(!ran.out.contains(&token()) && !ran.err.contains(&token()));
    let added = space::everything(&place);
    assert!(added.contains("X-Kênh"));

    let again = kept(&place, &["import", "../dump.json", "--json"], "").exits(0);
    assert_eq!(again.json()["headerPresets"], 0);
    assert_eq!(space::everything(&place), added);
}

#[test]
fn header_presets_are_taken_back_when_a_later_file_fails() {
    let place = Place::new();
    space::workspace(&place);
    presets(&place);
    postman(&place);
    let before = space::everything(&place);
    bare(&place, &["import", "../dump.json", "../shop.json"]).exits(2);
    assert_eq!(space::everything(&place), before);
}

#[test]
fn a_token_written_into_a_command_is_pointed_out_and_strict_fails_it() {
    let place = Place::new();
    space::workspace(&place);
    let curl = format!(
        "curl https://api.test/me -H 'Authorization: Bearer {}'",
        token()
    );
    let ran = kept(&place, &["import", "-", "--json"], &curl).exits(0);
    let plain = ran.json()["plainSecrets"].clone();
    assert_eq!(plain.as_array().unwrap().len(), 1, "{plain}");
    assert!(!ran.out.contains(&token()) && !ran.err.contains(&token()));

    let again = kept(&place, &["import", "-", "--strict"], &curl).exits(1);
    assert!(
        again.err.contains("Hardcoded passwords or tokens"),
        "{}",
        again.err
    );
    assert!(again.err.contains("authorization"), "{}", again.err);
    assert!(!again.out.contains(&token()) && !again.err.contains(&token()));
}

#[test]
fn the_header_name_of_an_api_key_is_not_called_a_token() {
    let place = Place::new();
    space::workspace(&place);
    let collection = |value: &str| {
        json!({
            "info": {
                "name": "Khóa",
                "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"
            },
            "auth": {"type": "apikey", "apikey": [
                {"key": "key", "value": "X-API-Key"},
                {"key": "value", "value": value},
                {"key": "in", "value": "header"}
            ]},
            "item": [{"name": "Xem", "request": {"method": "GET", "url": "https://api.test/me"}}]
        })
    };
    place.file("khoa.json", collection("{{khoa}}"));
    let ran = kept(&place, &["import", "../khoa.json", "--json"], "").exits(0);
    assert_eq!(ran.json()["plainSecrets"], json!([]));

    // A real hardcoded key is still pointed out, at the value field.
    place.file("khoa.json", collection(&token()));
    let ran = kept(
        &place,
        &["import", "../khoa.json", "--replace", "--json"],
        "",
    )
    .exits(0);
    let plain = ran.json()["plainSecrets"].clone();
    assert_eq!(plain.as_array().unwrap().len(), 1, "{plain}");
    assert_eq!(plain[0]["pointer"], "/auth/value");
}

#[test]
fn test_plans_of_jmeter_and_projects_of_soapui_are_imported_without_their_passwords() {
    for (file, format) in [
        ("jmeter/shop.jmx", "jmeter"),
        ("soapui/shop-soapui-project.xml", "soapui"),
    ] {
        let place = Place::new();
        space::workspace(&place);
        let source = concat!(env!("CARGO_MANIFEST_DIR"), "/../exchange/tests/fixtures/");
        let source = format!("{source}{file}");
        let seen = kept(&place, &["import", &source, "--dry-run", "--json"], "").exits(0);
        assert_eq!(seen.json()["files"][0]["format"], format);
        let ran = kept(&place, &["import", &source, "--json"], "").exits(0);
        let report = ran.json();
        assert_eq!(report["imported"][0]["kind"], "collection", "{report}");
        assert!(!report["notes"].as_array().unwrap().is_empty(), "{report}");
        assert_eq!(report["plainSecrets"], json!([]));
        kept(&place, &["lint", "--scripts"], "").exits(0);
    }
}

#[test]
fn what_is_imported_can_be_given_a_name() {
    let place = Place::new();
    space::workspace(&place);
    postman(&place);
    let ran = kept(
        &place,
        &["import", "../shop.json", "--name", "Bán hàng", "--json"],
        "",
    )
    .exits(0);
    assert_eq!(names(&ran.json()), ["Bán hàng"]);
    let curl = "curl https://api.test/a";
    let ran = kept(&place, &["import", "-", "--name", "Đã dán", "--json"], curl).exits(0);
    assert_eq!(names(&ran.json()), ["Đã dán"]);
    place.file("api.yaml", "openapi: 3.0.0\ninfo: {title: Kho, version: '1'}\npaths:\n  /a:\n    get:\n      responses: {}\n");
    let two = kept(
        &place,
        &["import", "../shop.json", "../api.yaml", "--name", "X"],
        "",
    )
    .exits(2);
    assert!(two.err.contains("--name"), "{}", two.err);
}

#[test]
fn a_script_that_will_not_run_is_pointed_out_after_importing() {
    let place = Place::new();
    space::workspace(&place);
    let collection = json!({
        "info": {
            "name": "Hỏng",
            "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"
        },
        "item": [{
            "name": "Một",
            "request": {"method": "GET", "url": "https://api.test/a"},
            "event": [{"listen": "test", "script": {"exec": ["if ("]}}]
        }]
    });
    place.file("hong.json", collection);
    let ran = kept(&place, &["import", "../hong.json", "--json"], "").exits(0);
    let wrong = ran.json()["scriptProblems"].clone();
    assert!(
        wrong[0]["file"].as_str().unwrap().contains("mot"),
        "{wrong}"
    );
    let strict = kept(&place, &["import", "../hong.json", "--strict"], "").exits(1);
    assert!(strict.err.contains("Script"), "{}", strict.err);
}

#[test]
fn a_collection_file_is_migrated_into_a_folder_of_yaml() {
    let place = Place::new();
    postman(&place);
    let migrate = |args: &[&str]| {
        let mut command = place.command(args);
        command.env("S1POST_DATA", place.path("data"));
        support::feed(command, b"")
    };
    let ran = migrate(&["collection", "migrate", "shop.json", "-o", "moi", "--json"]).exits(0);
    assert_eq!(names(&ran.json()), ["Cửa hàng 🛒"]);
    assert!(place.path("moi/s1post.yaml").exists());
    let request = place.path("moi/collections/cua-hang-shopping-cart/don/xem-don.yaml");
    let text = std::fs::read_to_string(&request).unwrap();
    assert!(text.contains("https://api.test/don"), "{text}");
    assert!(!ran.out.contains(&token()));

    // A folder holding other things is not mixed into, and a broken file leaves nothing behind.
    std::fs::create_dir_all(place.path("day")).unwrap();
    place.file("day/ghi-chu.txt", "của tôi");
    let refused = migrate(&["collection", "migrate", "shop.json", "-o", "day"]).exits(2);
    assert!(refused.err.contains("empty"), "{}", refused.err);
    assert!(!place.path("day/s1post.yaml").exists());
    place.file("hong.json", "{");
    migrate(&["collection", "migrate", "hong.json", "-o", "khong"]).exits(2);
    assert!(!place.path("khong").exists());

    // A machine without a secret store: stop, and clean up the unfinished folder.
    let mut command = place.command(&["collection", "migrate", "shop.json", "-o", "ci"]);
    command.env_clear().env("HOME", place.path("nha"));
    support::feed(command, b"").exits(2);
    assert!(!place.path("ci").exists());
}

#[test]
fn a_source_without_an_id_replaces_the_collection_of_the_same_name() {
    let place = Place::new();
    space::workspace(&place);
    let shop = |request: &str| {
        json!({
            "info": {
                "name": "Kho hàng",
                "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"
            },
            "item": [{"name": request, "request": {"method": "GET", "url": "https://kho.test"}}]
        })
    };
    place.file("kho.json", shop("Cũ"));
    kept(&place, &["import", "../kho.json"], "").exits(0);
    place.file("kho.json", shop("Mới"));
    let args = ["import", "../kho.json", "--replace", "--json"];
    let seen = kept(&place, &[&args[..], &["--dry-run"]].concat(), "").exits(0);
    let clash = seen.json()["files"][0]["collections"][0]["clash"].clone();
    assert_eq!(clash, "Kho hàng");

    let ran = kept(&place, &args, "").exits(0);
    assert_eq!(names(&ran.json()), ["Kho hàng"]);
    let listed = kept(&place, &["request", "list", "--json"], "").exits(0);
    let listed = listed.json();
    let listed = listed.as_array().unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0]["path"], "Kho hàng/Mới");

    // With no way to tell which one to replace, do not guess.
    kept(&place, &["import", "../kho.json"], "").exits(0);
    let all = kept(&place, &["collection", "list", "--json"], "")
        .exits(0)
        .json();
    let other = all.as_array().unwrap()[1]["id"].as_str().unwrap();
    kept(
        &place,
        &["collection", "update", other, "--name", "Kho hàng"],
        "",
    )
    .exits(0);
    let before = space::everything(&place);
    let refused = kept(&place, &args, "").exits(2);
    assert!(refused.out.contains("2 collection") || refused.err.contains("2 collection"));
    assert_eq!(space::everything(&place), before);
}

#[test]
fn a_broken_source_fails_the_command_while_the_others_still_go_in() {
    let place = Place::new();
    space::workspace(&place);
    postman(&place);
    place.file("broken.json", "{ \"info\": ");
    let args = ["import", "../shop.json", "../broken.json"];
    let mut seen = args.to_vec();
    seen.push("--dry-run");
    let ran = kept(&place, &seen, "").exits(1);
    assert!(ran.out.contains("broken.json"), "{}", ran.out);
    let ran = kept(&place, &args, "").exits(1);
    assert!(ran.out.contains("broken.json"), "{}", ran.out);
    let listed = kept(&place, &["collection", "list"], "").exits(0);
    assert!(listed.out.contains("Cửa hàng 🛒"), "{}", listed.out);
}
