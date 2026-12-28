//! `s1post dataset`: create, add sources, save views and query with SQL from the command line.

mod support;

use std::fs;

use serde_json::{Value, json};

use support::Place;

const PEOPLE: &str = "ma,ten,thanh pho\n007,An,Huế\n008,Bình,Huế\n009,Chi,Đà Nẵng\n";

fn put(place: &Place, name: &str, text: &str) {
    let path = place.path(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn workspace() -> Place {
    let place = Place::new();
    put(&place, "s1post.yaml", "s1post: 1\nid: w1\nname: Cửa hàng\n");
    place
}

fn done(place: &Place, args: &[&str]) -> Value {
    let ran = place
        .s1post(&[&["dataset"], args, &["--json"]].concat())
        .exits(0);
    let said = ran.json();
    assert_eq!(said["ok"], true, "{ran:?}");
    said
}

fn failed(place: &Place, args: &[&str]) -> Value {
    let ran = place
        .s1post(&[&["dataset"], args, &["--json"]].concat())
        .exits(1);
    let said = ran.json();
    assert_eq!(said["ok"], false, "{ran:?}");
    said["error"].clone()
}

/// Dataset `Khách` in the workspace, with source `khach` copied from a file outside.
fn loaded() -> Place {
    let place = workspace();
    let outside = tempfile::tempdir().unwrap();
    let csv = outside.path().join("khach.csv");
    fs::write(&csv, PEOPLE).unwrap();
    done(&place, &["create", "--name", "Khách"]);
    done(
        &place,
        &["source", "add", "Khách", "--file", csv.to_str().unwrap()],
    );
    place
}

#[test]
fn a_dataset_is_created_filled_and_asked() {
    let place = loaded();
    assert!(place.path("datasets/files/khach.csv").exists());

    let got = done(&place, &["get", "khách"]);
    assert_eq!(got["sources"][0]["name"], "khach");
    assert_eq!(got["sources"][0]["path"], "datasets/files/khach.csv");
    assert_eq!(got["sources"][0]["rows"], 3);
    assert_eq!(got["sources"][0]["columns"][2]["name"], "thanh pho");

    let asked = done(
        &place,
        &[
            "query",
            "Khách",
            "-q",
            "SELECT ma, ten FROM khach WHERE \"thanh pho\" = ? AND ten <> {{bo}}",
            "-p",
            "{{tp}}",
            "--env-var",
            "tp=Huế",
            "--env-var",
            "bo=An",
        ],
    );
    assert_eq!(asked["rows"], json!([["008", "Bình"]]));
    assert_eq!(asked["rowCount"], 1);
    assert_eq!(asked["columns"][1]["name"], "ten");

    let listed = done(&place, &["list"]);
    assert_eq!(listed["datasets"][0]["name"], "Khách");
    assert_eq!(listed["datasets"][0]["sources"], 1);

    let text = place
        .s1post(&[
            "dataset",
            "query",
            "Khách",
            "-q",
            "SELECT ma, ten FROM khach",
        ])
        .exits(0);
    assert_eq!(text.out, "ma   ten\n007  An\n008  Bình\n009  Chi\n");
    assert!(text.err.contains("3 rows"), "{text:?}");
}

#[test]
fn a_new_source_does_not_take_the_name_of_a_view() {
    let place = loaded();
    let query = "SELECT ten FROM khach";
    done(&place, &["view", "create", "Khách", "Tên", "-q", query]);
    let outside = tempfile::tempdir().unwrap();
    let csv = outside.path().join("tên.csv");
    fs::write(&csv, PEOPLE).unwrap();
    let file = csv.to_str().unwrap();

    let added = done(&place, &["source", "add", "Khách", "--file", file]);

    assert_eq!(added["name"], "tên_2");
    let taken = ["view", "create", "Khách", "KHACH", "-q", query];
    let error = failed(&place, &taken);
    assert!(
        error["message"]
            .to_string()
            .contains("same name as a source")
    );
}

#[test]
fn views_are_saved_changed_run_and_removed() {
    let place = loaded();
    let query = "SELECT ten FROM khach WHERE ma > ? ORDER BY ma";
    done(
        &place,
        &[
            "view",
            "create",
            "Khách",
            "--name",
            "Mã lớn",
            "--query",
            query,
        ],
    );
    let run = done(&place, &["view", "run", "Khách", "mã lớn", "-p", "007"]);
    assert_eq!(run["rows"], json!([["Bình"], ["Chi"]]));

    let error = failed(
        &place,
        &[
            "view",
            "create",
            "Khách",
            "Sai",
            "-q",
            "SELECT tuoi FROM khach",
        ],
    );
    assert_eq!(error["code"], "sql");
    assert!(
        error["message"]
            .as_str()
            .unwrap()
            .contains("no column named tuoi"),
        "{error}"
    );
    done(
        &place,
        &[
            "view",
            "create",
            "Khách",
            "Sai",
            "-q",
            "SELECT tuoi FROM khach",
            "--no-validate",
        ],
    );

    done(
        &place,
        &[
            "view",
            "update",
            "Khách",
            "Mã lớn",
            "--name",
            "Tất cả",
            "-q",
            "SELECT ten FROM khach",
        ],
    );
    // Renaming a source updates the view's SQL too.
    done(
        &place,
        &["source", "update", "Khách", "khach", "--name", "nguoi"],
    );
    let views = done(&place, &["view", "list", "Khách"]);
    assert_eq!(views["views"][0]["name"], "Tất cả");
    assert_eq!(views["views"][0]["query"], "SELECT ten FROM nguoi");
    let run = done(&place, &["view", "run", "Khách", "Tất cả"]);
    assert_eq!(run["rowCount"], 3);

    let removed = done(&place, &["view", "delete", "Khách", "Tất cả"]);
    assert_eq!(removed["query"], "SELECT ten FROM nguoi");
    let removed = done(&place, &["source", "remove", "Khách", "nguoi"]);
    assert_eq!(removed["viewsUsing"], json!(["Sai"]));
    assert!(place.path("datasets/files/khach.csv").exists());
    assert_eq!(
        done(&place, &["source", "list", "Khách"])["sources"],
        json!([])
    );
}

#[test]
fn a_query_may_start_with_a_comment() {
    let place = loaded();
    let query = "-- đếm khách\nSELECT count(*) AS n FROM khach";
    let asked = done(&place, &["query", "Khách", "-q", query]);
    assert_eq!(asked["rows"], json!([[3]]));
    done(&place, &["view", "create", "Khách", "Đếm", "-q", query]);
    done(
        &place,
        &["view", "update", "Khách", "Đếm", "--query", query],
    );
}

#[test]
fn a_dataset_file_outside_a_workspace_keeps_paths_beside_itself() {
    let place = Place::new();
    put(
        &place,
        "du-lieu/nguoi.json",
        r#"{"data": {"items": [{"ma": "1", "ten": "An"}]}}"#,
    );
    done(&place, &["create", "du-lieu/thu.yaml", "--name", "Thử"]);
    let added = done(
        &place,
        &[
            "source",
            "add",
            "du-lieu/thu.yaml",
            "--file",
            "du-lieu/nguoi.json",
            "--rows-path",
            "$.data.items",
        ],
    );
    assert_eq!(added["path"], "nguoi.json");
    assert_eq!(added["rows"], 1);
    let asked = done(
        &place,
        &["query", "du-lieu/thu.yaml", "-q", "SELECT ten FROM nguoi"],
    );
    assert_eq!(asked["rows"], json!([["An"]]));

    let text = place.read("du-lieu/thu.yaml");
    assert!(text.starts_with("kind: dataset\n"), "{text}");
    assert!(text.contains("path: nguoi.json"), "{text}");

    // Overwriting only when said, and only of a dataset file.
    let again = failed(&place, &["create", "du-lieu/thu.yaml", "--name", "Khác"]);
    assert_eq!(again["code"], "refused");
    put(&place, "khac.yaml", "a: 1\n");
    failed(
        &place,
        &["create", "khac.yaml", "--name", "Khác", "--force"],
    );
    assert_eq!(place.read("khac.yaml"), "a: 1\n");
}

#[test]
fn a_reference_keeps_the_file_where_it_is() {
    let place = workspace();
    let outside = tempfile::tempdir().unwrap();
    let csv = outside.path().join("2024 đơn.csv");
    fs::write(&csv, PEOPLE).unwrap();
    done(&place, &["create", "--name", "D"]);
    let added = done(
        &place,
        &[
            "source",
            "add",
            "D",
            "--file",
            csv.to_str().unwrap(),
            "--ref-only",
        ],
    );
    assert_eq!(added["name"], "data_2024_đơn");
    let path = added["path"].as_str().unwrap();
    assert!(
        path.ends_with("2024 đơn.csv") && path.starts_with('/'),
        "{path}"
    );
    assert!(!place.path("datasets/files").exists());
}

#[test]
fn failures_say_what_and_where_and_change_nothing() {
    let place = loaded();
    let before = place.read("datasets/khach.yaml");

    let missing = failed(&place, &["get", "Không có"]);
    assert_eq!(missing["code"], "missing");

    let written = failed(&place, &["query", "Khách", "-q", "DELETE FROM khach"]);
    assert_eq!(written["code"], "refused");
    let column = failed(&place, &["query", "Khách", "-q", "SELECT tuoi FROM khach"]);
    assert_eq!(column["at"], 7);
    let count = failed(&place, &["query", "Khách", "-q", "SELECT ?, ?", "-p", "1"]);
    assert_eq!(
        count["message"],
        "this query needs 2 parameters but got only 1"
    );

    let file = failed(
        &place,
        &["source", "add", "Khách", "--file", "khong-co.csv"],
    );
    assert_eq!(file["code"], "missing");
    put(&place, "rong.json", r#"{"result": {"items": []}}"#);
    let path = failed(
        &place,
        &[
            "source",
            "add",
            "Khách",
            "--file",
            "rong.json",
            "--rows-path",
            "$.data",
        ],
    );
    assert!(
        path["message"].as_str().unwrap().contains("$.data"),
        "{path}"
    );
    failed(
        &place,
        &[
            "source",
            "add",
            "Khách",
            "--file",
            "rong.json",
            "--name",
            "khach",
        ],
    );
    failed(
        &place,
        &["source", "update", "Khách", "khachs", "--name", "a"],
    );

    assert_eq!(place.read("datasets/khach.yaml"), before);
    assert!(!place.path("datasets/files/rong.json").exists());

    // Without `--json` errors go to stderr; a mistyped command exits with 2.
    let ran = place.s1post(&["dataset", "get", "Không có"]).exits(1);
    assert!(ran.err.contains("no dataset is named Không có"), "{ran:?}");
    place.s1post(&["dataset", "query", "Khách"]).exits(2);
}

#[test]
fn a_refused_source_leaves_no_copy_behind() {
    let place = loaded();
    put(&place, "khac/khach.csv", "ma\n1\n");
    let outside = tempfile::tempdir().unwrap();
    let csv = outside.path().join("khach.csv");
    fs::write(&csv, "ma\n2\n").unwrap();
    let clash = failed(
        &place,
        &[
            "source",
            "add",
            "Khách",
            "--file",
            csv.to_str().unwrap(),
            "--name",
            "KHACH",
        ],
    );
    assert_eq!(clash["code"], "refused");
    let files: Vec<_> = fs::read_dir(place.path("datasets/files"))
        .unwrap()
        .map(|file| file.unwrap().file_name())
        .collect();
    assert_eq!(files, ["khach.csv"]);
}

#[test]
fn a_broken_dataset_is_named_and_can_still_be_deleted() {
    let place = loaded();
    put(
        &place,
        "datasets/khach.yaml",
        "name: Khách\nsources: a: b\n",
    );
    let missing = failed(&place, &["delete", "Khách", "-y"]);
    let message = missing["message"].as_str().unwrap();
    assert!(message.contains("datasets/khach.yaml"), "{missing}");
    let listed = done(&place, &["list"]);
    let error = listed["datasets"][0]["error"].as_str().unwrap();
    assert!(error.starts_with("line 2: "), "{listed}");
    let read = failed(&place, &["get", "khach"]);
    assert!(
        read["message"].as_str().unwrap().contains("line 2"),
        "{read}"
    );

    done(&place, &["delete", "datasets/khach.yaml", "-y"]);
    assert!(!place.path("datasets/khach.yaml").exists());
    assert!(place.path("datasets/files/khach.csv").exists());
}

#[test]
fn deleting_needs_a_yes_and_keeps_the_data_files() {
    let place = loaded();
    let refused = failed(&place, &["delete", "Khách"]);
    assert_eq!(refused["code"], "refused");
    assert!(place.path("datasets/khach.yaml").exists());

    done(&place, &["delete", "Khách", "-y"]);
    assert!(!place.path("datasets/khach.yaml").exists());
    assert!(place.path("datasets/files/khach.csv").exists());
}
