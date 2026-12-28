//! `s1post search`.

mod space;
mod support;

use s1post_store::{DatasetDoc, Doc, MockDoc, VariableDoc, ViewDoc};
use serde_json::{Value, json};
use support::{Place, Ran};

fn run(place: &Place, args: &[&str]) -> Ran {
    let mut command = place.command(args);
    command.current_dir(place.path("w"));
    command.output().unwrap().into()
}

fn found(place: &Place, args: &[&str]) -> Vec<String> {
    let mut all = vec!["search"];
    all.extend(args);
    all.push("--json");
    let result = run(place, &all).exits(0).json();
    let results = result["results"].as_array().unwrap();
    let paths = results
        .iter()
        .map(|one| one["path"].as_str().unwrap().to_owned());
    paths.collect()
}

fn shop(place: &Place) {
    let mut files = space::workspace(place);
    space::environment(
        &mut files,
        "Thử nghiệm",
        vec![VariableDoc::new("gốc", "http://thu")],
    );
    run(place, &["collection", "create", "Cửa hàng 🛒"]).exits(0);
    run(place, &["folder", "create", "Cửa hàng 🛒", "Đơn hàng"]).exits(0);
    run(
        place,
        &[
            "request",
            "create",
            "Đơn hàng",
            "Tạo đơn",
            "--url",
            "{{gốc}}/api/don",
            "-X",
            "POST",
            "--body",
            "{\"ghi chú\": \"giao gấp\"}",
            "--tag",
            "chính",
        ],
    )
    .exits(0);
    run(
        place,
        &[
            "request",
            "create",
            "Đơn hàng",
            "Xem đơn",
            "--url",
            "{{gốc}}/api/don/1",
        ],
    )
    .exits(0);
    std::fs::create_dir_all(place.path("w/specs")).unwrap();
    place.file(
        "w/specs/kho.yaml",
        "openapi: 3.0.0\ninfo:\n  title: API kho hàng\n  version: '1'\npaths:\n  /kho:\n    get:\n      responses: {}\n",
    );
}

const CREATE: &str = "Cửa hàng 🛒/Đơn hàng/Tạo đơn";
const READ: &str = "Cửa hàng 🛒/Đơn hàng/Xem đơn";

#[test]
fn text_is_found_everywhere_without_caring_about_marks() {
    let place = Place::new();
    shop(&place);
    assert_eq!(found(&place, &["giao gap"]), [CREATE]);
    assert_eq!(found(&place, &["/api/don"]), [CREATE, READ]);
    assert_eq!(
        found(&place, &["kho", "--kind", "spec"]),
        ["specs/kho.yaml"]
    );
    let all = run(&place, &["search", "tạo", "--json"]).exits(0).json();
    assert_eq!(all["results"][0]["method"], "POST");
    assert_eq!(
        all["results"][0]["matches"][0],
        json!({"place": "name", "text": "Tạo đơn"})
    );
    let human = run(&place, &["search", "giao"]).exits(0);
    assert!(
        human.out.contains("POST") && human.out.contains("giao gấp"),
        "{}",
        human.out
    );
    let nothing = run(&place, &["search", "không-có-đâu"]).exits(0);
    assert!(nothing.err.contains("Nothing found"), "{}", nothing.err);
}

#[test]
fn results_are_filtered_by_fields() {
    let place = Place::new();
    shop(&place);
    assert_eq!(found(&place, &["--method", "get"]), [READ]);
    assert_eq!(found(&place, &["--tag", "chính"]), [CREATE]);
    assert_eq!(
        found(&place, &["--filter", "kind = request AND url ~ don/1"]),
        [READ]
    );
    assert_eq!(
        found(&place, &["--filter", "method IN (PUT, post)"]),
        [CREATE]
    );
    assert_eq!(
        found(&place, &["--filter", "variable = gốc"]),
        ["Thử nghiệm"]
    );
    assert_eq!(
        found(&place, &["đơn", "--in", "Đơn hàng", "--kind", "request"]),
        [CREATE, READ]
    );
    assert_eq!(
        found(&place, &["--kind", "collection", "--kind", "folder"]).len(),
        2
    );
    assert_eq!(
        found(&place, &["--kind", "request", "--limit", "1"]).len(),
        1
    );
    let wrong = run(&place, &["search", "--filter", "màu = đỏ", "--json"]).exits(2);
    assert_eq!(wrong.json()["error"]["code"], "usage");
    let regex = run(&place, &["search", "(", "--regex", "--json"]).exits(2);
    assert_eq!(regex.json()["error"]["code"], "usage");
}

#[test]
fn a_secret_that_was_typed_in_a_file_is_not_printed() {
    let place = Place::new();
    shop(&place);
    let value = ["Zx1Cv2Bn3", "Mq4Wp9Lk7"].concat();
    let request = run(&place, &["request", "get", READ, "--json"])
        .exits(0)
        .json();
    let file = place.path(&format!("w/{}", request["file"].as_str().unwrap()));
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(
        &file,
        format!("{text}headers:\n- name: Authorization\n  value: Bearer {value}\n"),
    )
    .unwrap();
    let ran = run(&place, &["search", "bearer", "--json"]).exits(0);
    assert_eq!(ran.json()["total"], 1);
    assert!(!ran.out.contains(&value), "{}", ran.out);
    let shown = run(&place, &["request", "get", READ]).exits(0);
    assert!(!shown.out.contains(&value), "{}", shown.out);
}

#[test]
fn workspaces_the_app_knows_can_be_searched_together() {
    let place = Place::new();
    shop(&place);
    let data = place.path("data");
    std::fs::create_dir_all(&data).unwrap();
    let db = s1post_local::Db::open(&data.join("s1post.db")).unwrap();
    let root = place.path("w").canonicalize().unwrap();
    db.remember_workspace("một", "một", &root.to_string_lossy(), "Cửa hàng 🛒")
        .unwrap();
    let search = |args: &[&str]| -> Value {
        let mut command = place.command(args);
        command.env("S1POST_DATA", &data);
        let ran: Ran = command.output().unwrap().into();
        ran.exits(0).json()
    };
    let spaces = search(&["search", "cua hang", "--kind", "workspace", "--json"]);
    assert_eq!(spaces["results"][0]["name"], "Cửa hàng 🛒");
    let all = search(&["search", "gấp", "--all-workspaces", "--json"]);
    assert_eq!(all["total"], 1);
}

#[test]
fn a_mock_is_found_by_its_name() {
    let place = Place::new();
    let mut files = space::workspace(&place);
    let doc = MockDoc {
        name: "Server đơn giả".to_owned(),
        ..MockDoc::default()
    };
    files.add(Doc::Mock(Box::new(doc)), &space::TOP).unwrap();
    assert_eq!(
        found(&place, &["don gia", "--kind", "mock"]),
        ["Server đơn giả"]
    );
}

#[test]
fn a_dataset_is_found_by_its_name_and_by_the_sql_of_a_view() {
    let place = Place::new();
    let mut files = space::workspace(&place);
    let doc = DatasetDoc {
        name: "Khách hàng".to_owned(),
        views: vec![ViewDoc {
            id: "v1".to_owned(),
            name: "Khách mới".to_owned(),
            query: "select * from khach where moi = 1".to_owned(),
            ..ViewDoc::default()
        }],
        ..DatasetDoc::default()
    };
    let id = files.add(Doc::Dataset(Box::new(doc)), &space::TOP).unwrap();
    assert_eq!(
        found(&place, &["khach hang", "--kind", "dataset"]),
        ["Khách hàng"]
    );
    assert_eq!(found(&place, &["from khach"]), ["Khách hàng"]);
    assert_eq!(
        found(&place, &["--filter", &format!("datasetId = {id}")]),
        ["Khách hàng"]
    );
}

#[test]
fn results_are_filtered_by_ids_types_and_a_json_expression() {
    let place = Place::new();
    shop(&place);
    let id = |args: &[&str]| {
        let mut all = args.to_vec();
        all.push("--json");
        let shown = run(&place, &all).exits(0).json();
        shown["id"].as_str().unwrap().to_owned()
    };
    let collection = id(&["collection", "get", "Cửa hàng 🛒"]);
    let request = id(&["request", "get", READ]);
    let requests = format!("collectionId = {collection} AND kind = request");
    assert_eq!(found(&place, &["--filter", &requests]), [CREATE, READ]);
    let one = format!("requestId IN ({request})");
    assert_eq!(found(&place, &["--filter", &one]), [READ]);
    assert_eq!(
        found(&place, &["--filter", "type = http-request"]),
        [CREATE, READ]
    );
    let json = r#"{"$and": [{"method": {"$in": ["post", "put"]}}, {"tag": {"$ne": "cũ"}}]}"#;
    // The JSON form beats the text form.
    assert_eq!(
        found(&place, &["--filter-json", json, "--filter", "method = get"]),
        [CREATE]
    );
    let nested = r#"{"$or": []}"#;
    let wrong = run(&place, &["search", "--filter-json", nested, "--json"]).exits(2);
    assert_eq!(wrong.json()["error"]["code"], "usage");
    assert_eq!(found(&place, &["--kind", "request", "-n", "1"]).len(), 1);
    let elsewhere = run(&place, &["search", "-w", ".", "giao", "--json"]).exits(0);
    assert_eq!(elsewhere.json()["total"], 1);
}

#[test]
fn a_long_result_list_is_read_page_by_page() {
    let place = Place::new();
    shop(&place);
    let page = |cursor: &[&str]| {
        let mut all = vec!["search", "", "--kind", "request", "-n", "1", "--json"];
        all.extend(cursor);
        run(&place, &all).exits(0).json()
    };
    let first = page(&[]);
    assert_eq!(first["total"], 2);
    let cursor = first["nextCursor"].as_str().unwrap().to_owned();
    let second = page(&["--cursor", &cursor]);
    assert_ne!(first["results"][0]["id"], second["results"][0]["id"]);
    assert_eq!(second["nextCursor"], serde_json::Value::Null);
    let shown = run(&place, &["search", "", "--kind", "request", "-n", "1"]).exits(0);
    assert!(shown.err.contains("--cursor 1"), "{}", shown.err);
}

#[test]
fn the_same_line_is_shown_once_for_a_request_and_its_examples() {
    let place = Place::new();
    shop(&place);
    run(
        &place,
        &["example", "create", "Tạo đơn", "Được", "--status", "201"],
    )
    .exits(0);
    let shown = run(&place, &["search", "api/don", "--method", "POST"]).exits(0);
    let count = shown.out.matches("{{gốc}}/api/don").count();
    assert_eq!(count, 1, "{}", shown.out);
}
