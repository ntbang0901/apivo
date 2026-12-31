//! `apivo spec check`.

mod space;
mod support;

use std::fs;

use support::{Place, Ran};

const SPEC: &str = "openapi: 3.0.3
info: { title: Shop }
servers: [{ url: 'https://shop.test' }]
paths:
  /pets:
    get:
      summary: List pets
      parameters: [{ name: limit, in: query, schema: { type: integer, example: 10 } }]
      responses: { '200': { description: ok } }
";

fn run(place: &Place, args: &[&str]) -> Ran {
    let mut command = place.command(args);
    command.current_dir(place.path("w"));
    command.output().unwrap().into()
}

/// The workspace `w` with the specification inside it, imported.
fn imported() -> Place {
    let place = Place::new();
    space::workspace(&place);
    fs::write(place.path("w/api.yaml"), SPEC).unwrap();
    run(&place, &["import", "api.yaml"]).exits(0);
    place
}

#[test]
fn drift_is_told_by_the_exit_code_and_nothing_is_written() {
    let place = imported();
    let same = run(&place, &["spec", "check", "Shop"]).exits(0);
    assert!(same.out.contains("matches api.yaml"), "{same:?}");

    let newer = SPEC.replace(
        "example: 10 } }]",
        "example: 10 } }, { name: sort, in: query, schema: { type: string } }]",
    ) + "  /owners:\n    get: { summary: List owners, responses: { '200': { description: ok } } }\n";
    fs::write(place.path("w/api.yaml"), newer).unwrap();
    let before = space::everything(&place);
    let differs = run(&place, &["spec", "check", "Shop", "--json"]).exits(1);
    let report = differs.json();
    assert_eq!(report["match"], false);
    let found = report["differences"].as_array().unwrap();
    let kinds: Vec<&str> = found
        .iter()
        .map(|one| one["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["changed", "new"], "{report:#}");
    assert_eq!(found[0]["parts"][0]["name"], "sort", "{report:#}");
    let said = run(&place, &["spec", "check", "Shop"]).exits(1);
    assert!(said.out.contains("param sort added"), "{said:?}");
    assert_eq!(space::everything(&place), before);
}

#[test]
fn a_linked_collection_has_nothing_to_report_to_lint() {
    let place = imported();
    let checked = run(&place, &["lint", "--fail-severity", "warning"]).exits(0);
    assert!(!checked.out.contains("spec"), "{checked:?}");
}

#[test]
fn what_cannot_be_read_is_not_drift() {
    let place = imported();
    run(&place, &["spec", "check", "Nothing"]).exits(2);
    run(&place, &["spec", "check"]).exits(2);
    run(&place, &["spec", "check", "Shop", "--spec", "gone.yaml"]).exits(2);
    fs::write(place.path("w/notes.txt"), "not a specification").unwrap();
    run(&place, &["spec", "check", "Shop", "--spec", "notes.txt"]).exits(2);
    run(&place, &["collection", "create", "Hand made"]).exits(0);
    let unlinked = run(&place, &["spec", "check", "Hand made"]).exits(2);
    assert!(unlinked.err.contains("--spec"), "{unlinked:?}");
}

#[test]
fn a_file_outside_the_workspace_is_read_only_when_named() {
    let place = Place::new();
    space::workspace(&place);
    fs::write(place.path("outside.yaml"), SPEC).unwrap();
    run(&place, &["import", "../outside.yaml"]).exits(0);

    let refused = run(&place, &["spec", "check", "Shop"]).exits(2);
    assert!(refused.err.contains("outside the workspace"), "{refused:?}");
    run(
        &place,
        &["spec", "check", "Shop", "--spec", "../outside.yaml"],
    )
    .exits(0);
}
