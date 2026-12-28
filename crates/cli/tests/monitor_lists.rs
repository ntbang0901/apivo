//! Long lists: choosing columns, dropping the header row and paging.

mod support;

use support::{
    Place,
    monitors::{command, workspace},
};

fn three_monitors() -> Place {
    let place = workspace();
    for name in ["Ba", "An", "Chi"] {
        let create = [
            "create",
            "--collection",
            "c1",
            "--name",
            name,
            "--no-run-now",
        ];
        command(&place, &create).exits(0);
    }
    place
}

#[test]
fn monitors_are_listed_a_page_at_a_time_with_the_chosen_columns() {
    let place = three_monitors();
    let args = [
        "list",
        "--columns",
        "name,health,collection",
        "--limit",
        "2",
    ];
    let first = command(&place, &args).exits(0);
    let lines: Vec<Vec<&str>> = first
        .out
        .lines()
        .map(|line| line.split("  ").filter(|cell| !cell.is_empty()).collect())
        .collect();
    let cells: Vec<Vec<&str>> = lines
        .iter()
        .map(|line| line.iter().map(|cell| cell.trim()).collect())
        .collect();
    assert_eq!(
        cells,
        [
            ["NAME", "HEALTH", "COLLECTION"],
            ["An", "unknown", "Đơn hàng"],
            ["Ba", "unknown", "Đơn hàng"],
        ]
    );
    let next = first.err.split("--cursor ").nth(1).unwrap().trim();
    let rest = command(
        &place,
        &[
            "list",
            "--columns",
            "name",
            "--no-headers",
            "--cursor",
            next,
        ],
    )
    .exits(0);
    assert_eq!(rest.out, "Chi\n");
    assert!(!rest.err.contains("--cursor"), "{}", rest.err);

    let paged = command(&place, &["list", "--json", "--cursor", next]).exits(0);
    assert_eq!(paged.json().as_array().unwrap().len(), 1);
    let lost = command(&place, &["list", "--cursor", "la"]).exits(2);
    assert!(lost.err.contains("--cursor"), "{}", lost.err);
    let wrong = command(&place, &["list", "--columns", "mau"]).exits(2);
    assert!(wrong.err.contains("collection"), "{}", wrong.err);
}

#[test]
fn older_runs_are_reached_from_the_number_the_last_page_ended_at() {
    let place = workspace();
    command(&place, &["create", "--collection", "c1", "--no-run-now"]).exits(0);
    for _ in 0..3 {
        command(&place, &["run", "Đơn hàng"]).exits(0);
    }
    let first = command(&place, &["runs", "Đơn hàng", "--limit", "2"]).exits(0);
    assert_eq!(first.out.lines().count(), 3, "{}", first.out);
    let next = first.err.split("--cursor ").nth(1).unwrap().trim();
    let args = [
        "runs",
        "Đơn hàng",
        "--limit",
        "2",
        "--cursor",
        next,
        "--json",
    ];
    let rest = command(&place, &args).exits(0);
    let points = rest.json();
    let points = points.as_array().unwrap();
    assert_eq!(points.len(), 1, "{}", rest.out);
    assert!(points[0]["id"].as_i64().unwrap() < next.parse().unwrap());
    assert!(!rest.err.contains("--cursor"), "{}", rest.err);
}

#[test]
fn a_filter_that_matches_nothing_does_not_claim_the_workspace_has_no_monitor() {
    let place = three_monitors();

    let filtered = command(&place, &["list", "--state", "paused"]).exits(0);

    assert!(filtered.err.contains("match"), "{}", filtered.err);
    assert!(!filtered.err.contains("create"), "{}", filtered.err);
    let empty = command(&workspace(), &["list"]).exits(0);
    assert!(empty.err.contains("create"), "{}", empty.err);
}

#[test]
fn a_page_of_nothing_is_refused_instead_of_saying_there_is_nothing() {
    let place = three_monitors();
    command(&place, &["run", "An"]).exits(0);
    for args in [
        &["list", "--limit", "0"][..],
        &["runs", "An", "--limit", "0"],
        &["metrics", "An", "--limit", "0"],
    ] {
        let refused = command(&place, args).exits(2);
        assert!(refused.err.contains("--limit"), "{}", refused.err);
    }
}

#[test]
fn every_request_of_a_very_long_run_is_listed() {
    let place = workspace();
    let create = ["create", "--collection", "c1", "-n", "1001", "--no-run-now"];
    command(&place, &create).exits(0);
    command(&place, &["run", "Đơn hàng"]).exits(0);
    let runs = command(&place, &["runs", "Đơn hàng", "--json"]).exits(0);
    let number = runs.json()[0]["id"].to_string();

    let one = command(&place, &["runs", "get", &number, "--json"]).exits(0);

    let listed = one.json()["requests"].as_array().unwrap().len();
    assert_eq!(listed, 2002);
}

#[test]
fn a_run_of_several_iterations_says_which_one_each_request_belongs_to() {
    let place = workspace();
    let create = ["create", "--collection", "c1", "-n", "2", "--no-run-now"];
    command(&place, &create).exits(0);
    command(&place, &["run", "Đơn hàng"]).exits(0);
    let number = command(&place, &["runs", "Đơn hàng", "--json"])
        .exits(0)
        .json()[0]["id"]
        .to_string();

    let one = command(&place, &["runs", "get", &number]).exits(0);

    let heads: Vec<&str> = one
        .out
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("Iteration") || line.starts_with("Tạo đơn"))
        .map(|line| line.split("  ").next().unwrap_or_default())
        .collect();
    assert_eq!(
        heads,
        ["Iteration 1", "Tạo đơn", "Iteration 2", "Tạo đơn"],
        "{}",
        one.out
    );
}
