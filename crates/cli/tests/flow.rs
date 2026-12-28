//! A whole round trip as users and CI scripts do it: set up, import, edit, send, run, check, search, export.

mod space;
mod support;

use serde_json::{Value, json};
use support::{Place, Ran};

fn token() -> String {
    ["s3cr3t", "-flow-", "77aa11"].concat()
}

fn at(place: &Place, args: &[&str], stdin: &str) -> Ran {
    let mut command = place.command(args);
    command
        .env("S1POST_DATA", place.path("data"))
        .current_dir(place.path("repo"));
    support::feed(command, stdin.as_bytes())
}

/// Runs a command that must succeed and leak no token, returning what it printed.
fn ok(place: &Place, args: &[&str]) -> Ran {
    let ran = at(place, args, "").exits(0);
    assert!(
        !ran.out.contains(&token()) && !ran.err.contains(&token()),
        "{args:?}: {ran:?}"
    );
    ran
}

fn keys(value: &Value) -> Vec<&str> {
    let mut keys: Vec<&str> = value
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    keys
}

#[test]
fn a_project_is_set_up_edited_run_and_exported_without_the_app() {
    let place = Place::with(json!({"/don": {"status": 200, "body": "{\"ok\": true}"}}));
    std::fs::create_dir(place.path("repo")).unwrap();
    place.file("repo/README.md", "# Cửa hàng\n");
    place.file(
        "repo/openapi.yaml",
        "openapi: 3.0.0\ninfo: {title: Kho, version: '1'}\npaths:\n  /hang:\n    get:\n      summary: Liệt kê hàng\n      responses: {'200': {description: ok}}\n",
    );
    place.file(
        "shop.json",
        json!({
            "info": {"name": "Cửa hàng", "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"},
            "variable": [{"key": "token", "value": token(), "type": "secret"}],
            "auth": {"type": "bearer", "bearer": [{"key": "token", "value": "{{token}}"}]},
            "item": [{"name": "Đơn", "item": [{"name": "Xem đơn", "request": {"method": "GET", "url": "{{base}}/cu"}}]}]
        }),
    );
    ok(&place, &["init", "--agent-note"]);
    ok(&place, &["import", "../shop.json"]);
    let base = format!("base={}", place.server.url(""));
    ok(&place, &["env", "create", "Thử", &base]);
    ok(
        &place,
        &[
            "request",
            "update",
            "Cửa hàng/Đơn/Xem đơn",
            "--url",
            "{{base}}/don",
            "--script-after",
            "pm.test('được', () => pm.response.to.have.status(200));",
        ],
    );

    let sent = ok(&place, &["send", "Xem đơn", "-e", "Thử", "--verbose"]);
    assert!(
        sent.err.contains("Authorization: Bearer ****"),
        "{}",
        sent.err
    );
    let server = place.server.requests();
    assert_eq!(
        server[0].header("Authorization"),
        Some(format!("Bearer {}", token()).as_str())
    );

    ok(&place, &["run", "s1post/collections/cua-hang", "-e", "Thử"]);
    let lint = ok(&place, &["lint", "--json"]).json();
    assert_eq!(keys(&lint), ["errors", "findings", "fixed", "warnings"]);
    let found = ok(&place, &["search", "don", "--kind", "request", "--json"]).json();
    assert_eq!(found["results"][0]["path"], "Cửa hàng/Đơn/Xem đơn");

    ok(&place, &["export", "Cửa hàng", "-o", "../ra.json"]);
    let exported = place.read_json("ra.json");
    let request = &exported["item"][0]["item"][0];
    assert_eq!(
        (&request["name"], &request["request"]["url"]["raw"]),
        (&json!("Xem đơn"), &json!("{{base}}/don"))
    );
    assert_eq!(exported["auth"]["type"], "bearer");
    assert!(!place.read("ra.json").contains(&token()));
    assert!(!everything(&place).contains(&token()));

    // The JSON shape scripts rely on.
    for (args, expected) in [
        (
            &["workspace", "get"][..],
            &[
                "counts",
                "description",
                "elements",
                "id",
                "listed",
                "name",
                "path",
            ][..],
        ),
        (
            &["status"],
            &[
                "agentNotes",
                "appData",
                "git",
                "initialized",
                "version",
                "workspace",
            ],
        ),
        (
            &["request", "get", "Xem đơn"],
            &[
                "auth",
                "body",
                "description",
                "examples",
                "file",
                "headers",
                "id",
                "kind",
                "method",
                "name",
                "params",
                "path",
                "pathParams",
                "scripts",
                "tags",
                "url",
            ],
        ),
        (
            &["import", "../shop.json", "--dry-run"],
            &["dryRun", "errors", "files", "ignored"],
        ),
    ] {
        let mut all = args.to_vec();
        all.push("--json");
        assert_eq!(keys(&ok(&place, &all).json()), expected, "{args:?}");
    }

    let typo = at(&place, &["request", "updte"], "").exits(2);
    assert!(typo.err.contains("update"), "{}", typo.err);
}

fn everything(place: &Place) -> String {
    let mut all = String::new();
    let mut waiting = vec![place.path("repo")];
    while let Some(folder) = waiting.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            match path.is_dir() {
                true => waiting.push(path),
                false => all += &String::from_utf8_lossy(&std::fs::read(&path).unwrap()),
            }
        }
    }
    all
}
