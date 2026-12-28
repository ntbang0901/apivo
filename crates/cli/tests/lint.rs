//! `s1post lint`.

mod space;
mod support;

use s1post_store::VariableDoc;
use serde_json::{Value, json};
use support::{Place, Ran};

fn run(place: &Place, args: &[&str]) -> Ran {
    let mut command = place.command(args);
    command.current_dir(place.path("w"));
    command.output().unwrap().into()
}

/// A workspace with a collection, a request with a duplicate ID, an unknown key and a broken script.
fn broken(place: &Place) {
    let mut files = space::workspace(place);
    space::environment(&mut files, "Máy 🖥", vec![VariableDoc::new("a", "1")]);
    run(place, &["collection", "create", "Cửa hàng"]).exits(0);
    run(
        place,
        &[
            "request",
            "create",
            "Cửa hàng",
            "Một",
            "--url",
            "http://a",
            "--script-after",
            "@s.js",
        ],
    )
    .exits(2);
    run(
        place,
        &[
            "request",
            "create",
            "Cửa hàng",
            "Một",
            "--url",
            "http://a",
            "--script-after",
            "pm.environmnt.get('a');",
        ],
    )
    .exits(0);
    let first = place.path("w/collections/cua-hang/mot.yaml");
    let copy = place.path("w/collections/cua-hang/hai.yaml");
    let text = std::fs::read_to_string(&first).unwrap();
    std::fs::write(
        &copy,
        format!(
            "{}ghiChu: của tôi\n",
            text.replace("name: Một", "name: Hai")
        ),
    )
    .unwrap();
}

#[test]
fn a_clean_workspace_passes() {
    let place = Place::new();
    space::workspace(&place);
    let clean = run(&place, &["lint"]).exits(0);
    assert_eq!(clean.out, "");
    assert!(clean.err.contains("No problems"), "{}", clean.err);
    let json = run(&place, &["lint", "--json"]).exits(0).json();
    assert_eq!(
        json,
        json!({"findings": [], "errors": 0, "warnings": 0, "fixed": 0})
    );
}

#[test]
fn problems_are_located_and_fixable_ones_are_fixed() {
    let place = Place::new();
    broken(&place);
    let found = run(&place, &["lint"]).exits(1);
    assert!(
        found.out.contains("collections/cua-hang/mot.yaml:"),
        "{}",
        found.out
    );
    let all = run(&place, &["lint", "--json"]).exits(1).json();
    let codes: Vec<&str> = all["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|one| one["code"].as_str())
        .collect();
    assert!(
        codes.contains(&"duplicateId") && codes.contains(&"unknownKey"),
        "{codes:?}"
    );

    // An unknown key is text the user wrote, so `--fix` does not remove it by itself.
    let fixed = run(&place, &["lint", "--fix", "--json"]).exits(0).json();
    assert_eq!(
        (fixed["errors"].as_u64(), fixed["fixed"].as_u64()),
        (Some(0), Some(1))
    );
    assert!(
        place
            .read("w/collections/cua-hang/hai.yaml")
            .contains("của tôi")
    );
    run(&place, &["lint", "--fail-severity", "warning"]).exits(1);
    run(
        &place,
        &[
            "lint",
            "--fix",
            "--drop-unknown",
            "--fail-severity",
            "warning",
        ],
    )
    .exits(0);
    assert!(
        !place
            .read("w/collections/cua-hang/hai.yaml")
            .contains("của tôi")
    );
}

#[test]
fn one_place_can_be_checked_alone() {
    let place = Place::new();
    broken(&place);
    run(&place, &["lint", "Máy 🖥"]).exits(0);
    run(&place, &["lint", "globals"]).exits(0);
    run(&place, &["lint", "environments"]).exits(0);
    run(&place, &["lint", "Cửa hàng"]).exits(1);
    let none = run(&place, &["lint", "Không có", "--json"]).exits(2);
    assert_eq!(none.json()["error"]["code"], "not_found");
    let outside = place.s1post(&["lint", "w/environments", "--json"]).exits(0);
    assert_eq!(outside.json()["errors"], 0);

    place.file("w/environments/may.yaml", "name: [\n");
    let yaml = run(&place, &["lint", "environments", "--json"])
        .exits(1)
        .json();
    assert_eq!(yaml["findings"][0]["code"], "broken");
    assert!(yaml["findings"][0]["line"].as_u64().unwrap() >= 1);
}

#[test]
fn ci_annotations_follow_each_format() {
    let place = Place::new();
    broken(&place);
    let github = place
        .s1post(&["lint", "--workspace", "w", "--format", "github"])
        .exits(1);
    assert!(
        github.out.contains("::error file=w/collections/cua-hang/"),
        "{}",
        github.out
    );
    let gitlab = run(&place, &["lint", "--format", "gitlab"]).exits(1);
    let list: Value = gitlab.json();
    assert_eq!(
        list[0]["location"]["path"]
            .as_str()
            .unwrap()
            .split('/')
            .next(),
        Some("collections")
    );
    assert!(list[0]["fingerprint"].is_string());
}

#[test]
fn scripts_are_checked_for_members_that_do_not_exist() {
    let place = Place::new();
    broken(&place);
    let found = run(&place, &["lint", "--scripts", "--json"])
        .exits(1)
        .json();
    let first = &found["findings"][0];
    assert_eq!(first["code"], "script");
    assert!(
        first["message"].as_str().unwrap().contains("pm.environmnt"),
        "{first}"
    );
    run(
        &place,
        &[
            "request",
            "update",
            "Một",
            "--script-after",
            "pm.environment.get('a');",
        ],
    )
    .exits(0);
    run(&place, &["request", "update", "Hai", "--script-after", ""]).exits(0);
    run(&place, &["lint", "--scripts"]).exits(0);
}

/// People often copy a file several times, and every copy has the same ID.
#[test]
fn every_problem_that_can_be_fixed_is_fixed_in_one_go() {
    let place = Place::new();
    space::workspace(&place);
    run(&place, &["collection", "create", "C"]).exits(0);
    run(&place, &["request", "create", "C", "Một"]).exits(0);
    let text = std::fs::read_to_string(place.path("w/collections/c/mot.yaml")).unwrap();
    for number in 0..12 {
        let copy = place.path(&format!("w/collections/c/bản-{number}.yaml"));
        std::fs::write(copy, format!("{text}lạ1: 1\nlạ2: 2\n")).unwrap();
    }
    let fixed = run(&place, &["lint", "--fix", "--drop-unknown", "--json"]).exits(0);
    let fixed = fixed.json();
    assert_eq!(
        (&fixed["errors"], &fixed["warnings"]),
        (&json!(0), &json!(0))
    );
    assert!(fixed["fixed"].as_u64().unwrap() >= 36, "{fixed}");
}

#[test]
fn every_member_the_engine_has_passes_and_so_does_a_top_level_await() {
    let place = Place::with(json!({"/a": {"status": 200}}));
    space::workspace(&place);
    run(&place, &["collection", "create", "C"]).exits(0);
    let url = place.server.url("/a");
    let list = "const has = (at, one) => Object.getOwnPropertyNames(one).map((name) => `${at}.${name};`).join(' ');\nconsole.log('[' + has('pm', pm) + has('pm.execution', pm.execution) + ']');\nawait null;";
    run(&place, &["request", "create", "C", "R", "--url", &url]).exits(0);
    run(&place, &["request", "update", "R", "--script-before", list]).exits(0);
    let shown = run(&place, &["run", "C"]).exits(0).out;
    let members = shown.split_once('[').unwrap().1.split_once(']').unwrap().0;
    assert!(members.contains("pm.sendRequest;"), "{shown}");
    let script = format!("{members}\nawait pm.vault.get('a');");
    run(
        &place,
        &["request", "update", "R", "--script-after", &script],
    )
    .exits(0);
    let ran = run(&place, &["lint", "--scripts"]);
    assert_eq!(ran.code, 0, "{}{}", ran.out, ran.err);
}

#[test]
fn a_specification_that_cannot_be_read_is_an_error_of_the_workspace() {
    let place = Place::new();
    space::workspace(&place);
    let good = "openapi: 3.0.0\ninfo: {title: Kho, version: '1'}\npaths:\n  /a:\n    get: {responses: {'200': {description: ok}}}\n";
    place.file("w/kho.yaml", good);
    run(&place, &["lint"]).exits(0);
    place.file("w/hong.json", "{\"openapi\": \"3.0.0\", \"info\": {");
    let ran = run(&place, &["lint"]).exits(1);
    assert!(ran.out.starts_with("hong.json:"), "{}", ran.out);
    assert!(!ran.out.contains("kho.yaml"), "{}", ran.out);
    run(&place, &["lint", "kho.yaml"]).exits(0);
}

#[test]
fn the_code_of_a_mock_is_checked_with_the_other_scripts() {
    let place = Place::new();
    space::workspace(&place);
    let home = place.path("w/mocks/gia");
    std::fs::create_dir_all(home.join("lib")).unwrap();
    let doc = "id: m1\nname: Giả\nport: 4501\nanswers: code\nscenarios:\n  - name: default\n    default: true\n";
    std::fs::write(home.join("mock.yaml"), doc).unwrap();
    std::fs::write(home.join("default.js"), "await pm.state.get('a');\n").unwrap();
    std::fs::write(home.join("lib/chung.js"), "module.exports = 1;\n").unwrap();
    run(&place, &["lint"]).exits(0);
    run(&place, &["lint", "--scripts"]).exits(0);

    std::fs::write(home.join("lib/chung.js"), "module.exports = (;\n").unwrap();
    let ran = run(&place, &["lint", "--scripts"]).exits(1);
    assert!(ran.out.contains("mocks/gia/lib/chung.js"), "{}", ran.out);
    assert!(!ran.out.contains("default.js"), "{}", ran.out);
}
