//! `s1post collection`, `folder`, `request` and `example`.

mod space;
mod support;

use std::thread;

use serde_json::{Value, json};
use support::{Place, Ran};

fn run(place: &Place, args: &[&str]) -> Ran {
    let mut command = place.command(args);
    command.current_dir(place.path("w"));
    command.output().unwrap().into()
}

/// Commands run on a machine that has the app's data.
fn kept(place: &Place, args: &[&str]) -> Ran {
    let mut command = place.command(args);
    command
        .env("S1POST_DATA", place.path("data"))
        .current_dir(place.path("w"));
    command.output().unwrap().into()
}

fn ok(place: &Place, args: &[&str]) -> Value {
    let mut all = args.to_vec();
    all.push("--json");
    run(place, &all).exits(0).json()
}

fn shop(place: &Place) {
    space::workspace(place);
    run(
        place,
        &[
            "collection",
            "create",
            "Cửa hàng 🛒",
            "--description",
            "API bán hàng",
        ],
    )
    .exits(0);
    run(place, &["folder", "create", "Cửa hàng 🛒", "Đơn hàng"]).exits(0);
    run(
        place,
        &[
            "request",
            "create",
            "Đơn hàng",
            "Xem đơn",
            "--url",
            "{{base}}/don/:id?đủ=1",
            "--path-param",
            "id=7",
        ],
    )
    .exits(0);
}

const SEE: &str = "Cửa hàng 🛒/Đơn hàng/Xem đơn";

#[test]
fn a_tree_is_built_listed_and_read() {
    let place = Place::new();
    shop(&place);
    let request = ok(&place, &["request", "get", "Xem đơn"]);
    assert_eq!(request["path"], SEE);
    assert_eq!(request["method"], "GET");
    assert_eq!(request["url"], "{{base}}/don/:id");
    assert_eq!(
        request["params"][0],
        json!({"name": "đủ", "value": "1", "enabled": true, "description": ""})
    );
    assert_eq!(request["pathParams"][0]["value"], "7");
    assert_eq!(request["body"], json!({"type": "none"}));
    assert_eq!(request["auth"], Value::Null);
    let file = request["file"].as_str().unwrap();
    assert_eq!(ok(&place, &["request", "get", file])["id"], request["id"]);
    assert_eq!(
        ok(&place, &["request", "get", request["id"].as_str().unwrap()])["path"],
        SEE
    );

    let collections = ok(&place, &["collection", "list"]);
    assert_eq!(collections[0]["requests"], 1);
    let tree = ok(&place, &["collection", "get", "Cửa hàng 🛒"]);
    assert_eq!(tree["items"][0]["items"][0]["method"], "GET");
    let listed = ok(
        &place,
        &["request", "list", "Cửa hàng 🛒", "--method", "get"],
    );
    assert_eq!(listed[0]["url"], "{{base}}/don/:id");
    assert_eq!(
        ok(&place, &["request", "list", "--method", "PUT"]),
        json!([])
    );
    assert_eq!(ok(&place, &["folder", "list"])[0]["name"], "Đơn hàng");
    let shown = run(&place, &["collection", "get", "Cửa hàng 🛒"]).exits(0);
    assert!(
        shown.out.contains("Đơn hàng/") && shown.out.contains("GET Xem đơn"),
        "{}",
        shown.out
    );
}

#[test]
fn many_changes_are_written_at_once_and_nothing_changes_without_a_reason() {
    let place = Place::new();
    shop(&place);
    place.file("w/body.json", "{\"mã\": 9007199254740993}");
    let args = [
        "request",
        "update",
        SEE,
        "--method",
        "put",
        "--header",
        "Accept: application/json",
        "--header",
        "X-Bỏ: 1",
        "--body",
        "@body.json",
        "--param",
        "trang=2",
        "--remove-param",
        "đủ",
        "--script-after",
        "pm.test('được', () => {});",
        "--auth",
        "bearer",
        "--bearer",
        "{{token}}",
    ];
    assert_eq!(ok(&place, &args)["changed"], true);
    let request = ok(&place, &["request", "get", SEE]);
    assert_eq!(request["method"], "PUT");
    assert_eq!(
        request["body"],
        json!({"type": "json", "text": "{\"mã\": 9007199254740993}"})
    );
    assert_eq!(request["params"][0]["name"], "trang");
    assert_eq!(
        request["auth"],
        json!({"type": "bearer", "params": {"token": "{{token}}"}})
    );
    assert_eq!(
        request["scripts"]["afterResponse"],
        "pm.test('được', () => {});"
    );

    let file = place.path(&format!("w/{}", request["file"].as_str().unwrap()));
    let before = std::fs::read(&file).unwrap();
    assert_eq!(
        ok(&place, &["request", "update", SEE, "--method", "PUT"])["changed"],
        false
    );
    assert_eq!(std::fs::read(&file).unwrap(), before);
    ok(
        &place,
        &[
            "request",
            "update",
            SEE,
            "--remove-header",
            "x-bỏ",
            "--auth",
            "inherit",
        ],
    );
    let request = ok(&place, &["request", "get", SEE]);
    assert_eq!(request["headers"].as_array().unwrap().len(), 1);
    assert_eq!(request["auth"], Value::Null);

    ok(
        &place,
        &[
            "request",
            "update",
            SEE,
            "--body-type",
            "none",
            "--name",
            "Xem lại",
        ],
    );
    let renamed = ok(&place, &["request", "get", "Xem lại"]);
    assert!(
        renamed["file"].as_str().unwrap().ends_with("xem-lai.yaml"),
        "{renamed}"
    );
    ok(
        &place,
        &[
            "request",
            "update",
            "Xem lại",
            "--form",
            "a=1",
            "--form",
            "tệp=@body.json",
        ],
    );
    let form = ok(&place, &["request", "get", "Xem lại"]);
    assert_eq!(form["body"]["type"], "multipart");
    assert_eq!(form["body"]["parts"][1]["files"], json!(["body.json"]));
}

#[test]
fn a_literal_secret_is_not_written_to_a_file() {
    let place = Place::new();
    shop(&place);
    let value = ["Zx1Cv2Bn3", "Mq4Wp9Lk7"].concat();
    let bearer = format!("Authorization: Bearer {value}");
    let password = format!("an:{value}");
    let url = format!("http://a/?api_key={value}");
    for args in [
        vec!["--header", bearer.as_str()],
        vec!["--bearer", value.as_str()],
        vec!["--user", password.as_str()],
        vec!["--url", url.as_str()],
    ] {
        let mut all = vec!["request", "update", SEE];
        all.extend(args);
        all.push("--json");
        let refused = run(&place, &all).exits(2);
        assert_eq!(refused.json()["error"]["code"], "refused");
        assert!(
            !refused.out.contains(&value) && !refused.err.contains(&value),
            "{refused:?}"
        );
    }
    assert!(!space::everything(&place).contains(&value));
}

#[test]
fn mistakes_name_the_places_and_touch_nothing() {
    let place = Place::new();
    shop(&place);
    run(&place, &["folder", "create", "Cửa hàng 🛒", "Kho"]).exits(0);
    run(&place, &["request", "create", "Kho", "Xem đơn"]).exits(0);
    let many = run(
        &place,
        &["request", "update", "Xem đơn", "--method", "PUT", "--json"],
    )
    .exits(2);
    let matches = &many.json()["error"]["matches"];
    let paths: Vec<_> = matches
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["path"].clone())
        .collect();
    assert_eq!(paths, [SEE, "Cửa hàng 🛒/Kho/Xem đơn"]);
    assert_eq!(
        ok(&place, &["request", "get", "Kho/Xem đơn"])["method"],
        "GET"
    );

    let none = run(&place, &["request", "get", "Không có", "--json"]).exits(2);
    assert_eq!(none.json()["error"]["code"], "not_found");
    let wrong = run(&place, &["folder", "get", SEE]).exits(2);
    assert!(wrong.err.contains("no folder matches"), "{}", wrong.err);
    let twin = run(&place, &["request", "create", "Kho", "Xem đơn"]).exits(0);
    assert!(
        twin.err.contains("an item of that name already exists"),
        "{}",
        twin.err
    );
}

#[test]
fn deleting_needs_yes_and_the_trash_keeps_it() {
    let place = Place::new();
    shop(&place);
    let asked = run(&place, &["folder", "delete", "Đơn hàng"]).exits(2);
    assert!(asked.err.contains("--yes"), "{}", asked.err);
    let mut command = place.command(&["folder", "rm", "Đơn hàng", "--yes", "--json"]);
    command
        .env("S1POST_DATA", place.path("data"))
        .current_dir(place.path("w"));
    // With the app's data, what was deleted shows in the app's trash.
    let mut secret = place.command(&["secret", "create", "a"]);
    secret.env("S1POST_DATA", place.path("data"));
    support::feed(secret, b"giatri123").exits(0);
    let gone: Ran = command.output().unwrap().into();
    assert_eq!(gone.exits(0).json()["inside"], 1);
    let db = s1post_local::Db::open(&place.path("data/s1post.db")).unwrap();
    let trash = db.trash().unwrap();
    assert_eq!((trash.len(), trash[0].name.as_str()), (1, "Đơn hàng"));
    assert_eq!(ok(&place, &["request", "list"]), json!([]));
}

#[test]
fn examples_are_added_read_edited_and_removed() {
    let place = Place::new();
    shop(&place);
    let made = ok(
        &place,
        &[
            "example",
            "create",
            SEE,
            "Không thấy/404",
            "--status",
            "404",
            "--body",
            "{\"lỗi\":true}",
            "-H",
            "Content-Type: application/json",
        ],
    );
    let key = format!("{SEE}/Không thấy/404");
    let read = ok(&place, &["example", "get", &key]);
    assert_eq!(read["response"]["status"], 404);
    assert_eq!(read["request"]["url"], "{{base}}/don/:id");
    let id = made["id"].as_str().unwrap();
    assert_eq!(
        ok(&place, &["example", "update", id, "--status", "410"])["changed"],
        true
    );
    assert_eq!(ok(&place, &["example", "list", SEE])[0]["status"], 410);
    let taken = run(
        &place,
        &["example", "create", SEE, "Không thấy/404", "--json"],
    )
    .exits(2);
    assert_eq!(taken.json()["error"]["code"], "conflict");
    run(&place, &["example", "delete", &key, "--yes"]).exits(0);
    assert_eq!(ok(&place, &["example", "list", SEE]), json!([]));
}

#[test]
fn a_websocket_is_created_read_changed_and_listed_as_one() {
    let place = Place::new();
    shop(&place);
    let made = ok(
        &place,
        &[
            "request",
            "create",
            "Đơn hàng",
            "Nghe đơn",
            "--type",
            "websocket",
            "--url",
            "wss://x.test/don?kenh=1",
        ],
    );
    assert_eq!(made["kind"], "websocket");
    let tree = run(&place, &["collection", "get", "Cửa hàng 🛒"]).exits(0);
    assert!(tree.out.contains("WS Nghe đơn"), "{}", tree.out);
    let listed = ok(&place, &["request", "list"]);
    assert_eq!(listed[1]["method"], "WS");
    assert_eq!(ok(&place, &["collection", "list"])[0]["requests"], 2);

    ok(
        &place,
        &["request", "update", "Nghe đơn", "-H", "X-Kênh: web"],
    );
    let read = ok(&place, &["request", "get", "Nghe đơn"]);
    assert_eq!(read["url"], "wss://x.test/don");
    assert_eq!(read["headers"][0]["name"], "X-Kênh");
    let body = run(&place, &["request", "update", "Nghe đơn", "-d", "x"]).exits(2);
    assert!(body.err.contains("WebSocket"), "{}", body.err);
    run(&place, &["request", "delete", "Nghe đơn", "--yes"]).exits(0);
    assert_eq!(
        ok(&place, &["request", "list"]).as_array().unwrap().len(),
        1
    );
}

#[test]
fn a_grpc_call_made_in_the_app_is_read_changed_searched_and_never_sent() {
    let place = Place::new();
    shop(&place);
    let home = ok(&place, &["collection", "get", "Cửa hàng 🛒"])["file"].clone();
    let home = place.path(&format!("w/{}", home.as_str().unwrap()));
    let file = home.with_file_name("dat-don.yaml");
    std::fs::write(
        &file,
        "kind: grpc\nid: grpc-dat-don\nname: Đặt đơn\nurl: grpc://don.test:50051\n\
         method: shop.Orders/Create\nmessages:\n  - name: Một đơn\n    text: '{\"so\": 1}'\n",
    )
    .unwrap();

    let tree = run(&place, &["collection", "get", "Cửa hàng 🛒"]).exits(0);
    assert!(tree.out.contains("gRPC Đặt đơn"), "{}", tree.out);
    ok(
        &place,
        &[
            "request",
            "update",
            "Đặt đơn",
            "--url",
            "grpcs://don.test:443",
            "-H",
            "x-kenh: web",
        ],
    );
    let read = ok(&place, &["request", "get", "Đặt đơn"]);
    assert_eq!(read["url"], "grpcs://don.test:443");
    assert_eq!(read["grpcMethod"], "shop.Orders/Create");
    assert_eq!(read["metadata"][0]["name"], "x-kenh");
    assert_eq!(read["messages"][0]["name"], "Một đơn");
    let shown = run(&place, &["request", "get", "Đặt đơn"]).exits(0);
    assert!(shown.out.contains("shop.Orders/Create"), "{}", shown.out);
    let told = run(&place, &["describe", "Đặt đơn"]).exits(0);
    assert!(told.out.contains("## Message Một đơn"), "{}", told.out);
    let context = run(&place, &["workspace", "context"]).exits(0);
    assert!(
        context.out.contains("gRPC Cửa hàng 🛒/Đặt đơn"),
        "{}",
        context.out
    );

    let body = run(&place, &["request", "update", "Đặt đơn", "-d", "x"]).exits(2);
    assert!(body.err.contains("gRPC"), "{}", body.err);
    let sent = run(&place, &["send", "Đặt đơn"]).exits(2);
    assert!(sent.err.contains("gRPC"), "{}", sent.err);
    run(&place, &["request", "delete", "Đặt đơn", "--yes"]).exits(0);
    assert!(!file.exists());
}

#[test]
fn a_method_that_cannot_be_sent_is_refused_and_params_can_be_cleared() {
    let place = Place::new();
    shop(&place);
    let wrong = run(&place, &["request", "update", "Xem đơn", "-X", "GE T"]).exits(2);
    assert!(wrong.err.contains("method"), "{}", wrong.err);
    ok(&place, &["request", "update", "Xem đơn", "-X", "{{cach}}"]);
    ok(
        &place,
        &[
            "request",
            "update",
            "Xem đơn",
            "--clear-params",
            "--rename",
            "Đọc đơn",
        ],
    );
    let read = ok(&place, &["request", "get", "Đọc đơn"]);
    assert_eq!(read["params"], json!([]));
}

#[test]
fn an_example_says_its_status_and_can_take_the_request_again() {
    let place = Place::new();
    shop(&place);
    ok(&place, &["example", "create", "Xem đơn", "Được"]);
    let shown = run(&place, &["example", "get", "Xem đơn/Được"]).exits(0);
    assert!(shown.out.contains("200 OK"), "{}", shown.out);
    ok(
        &place,
        &[
            "example",
            "update",
            "Xem đơn/Được",
            "--status",
            "202",
            "--status-text",
            "Đã nhận",
            "--clear-request",
        ],
    );
    let read = ok(&place, &["example", "get", "Xem đơn/Được"]);
    assert_eq!(read["response"]["reason"], "Đã nhận");
    assert_eq!(read["request"], Value::Null);
    ok(&place, &["request", "update", "Xem đơn", "-X", "PUT"]);
    ok(
        &place,
        &["example", "update", "Xem đơn/Được", "--copy-request"],
    );
    let read = ok(&place, &["example", "get", "Xem đơn/Được"]);
    assert_eq!(read["request"]["method"], "PUT");
}

#[test]
fn lists_can_be_narrowed_by_name() {
    let place = Place::new();
    shop(&place);
    run(&place, &["collection", "create", "Kho"]).exits(0);
    run(&place, &["env", "create", "Thử"]).exits(0);
    run(&place, &["env", "create", "Thật"]).exits(0);
    let found = ok(&place, &["collection", "list", "--filter", "cua hang"]);
    assert_eq!(found, json!([]));
    let found = ok(&place, &["collection", "list", "-f", "cửa hàng"]);
    assert_eq!(found[0]["name"], "Cửa hàng 🛒");
    assert_eq!(found.as_array().unwrap().len(), 1);
    let found = ok(&place, &["env", "list", "--filter", "thử"]);
    assert_eq!(found.as_array().unwrap().len(), 1);
}

#[test]
fn the_request_of_an_example_is_edited_field_by_field() {
    let place = Place::new();
    shop(&place);
    ok(&place, &["example", "create", "Xem đơn", "Được"]);
    let before = ok(&place, &["request", "get", "Xem đơn"]);
    ok(
        &place,
        &[
            "example",
            "update",
            "Xem đơn/Được",
            "--url",
            "{{base}}/don/7?du=1",
            "--method",
            "patch",
            "--request-header",
            "X-Ca: tối",
            "--request-param",
            "trang=2",
            "--request-body",
            "{\"a\": 1}",
        ],
    );
    let read = ok(&place, &["example", "get", "Xem đơn/Được"]);
    let request = &read["request"];
    assert_eq!(request["method"], "PATCH");
    assert_eq!(request["url"], "{{base}}/don/7");
    assert_eq!(request["body"]["type"], "json");
    assert_eq!(request["body"]["text"], "{\"a\": 1}");
    let named = |list: &str| {
        let rows = request[list].as_array().unwrap();
        rows.iter()
            .map(|row| {
                format!(
                    "{}={}",
                    row["name"].as_str().unwrap(),
                    row["value"].as_str().unwrap()
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(named("headers"), ["X-Ca=tối"]);
    assert_eq!(named("params"), ["du=1", "trang=2"]);
    // The saved request does not follow the example.
    let after = ok(&place, &["request", "get", "Xem đơn"]);
    assert_eq!(
        (&after["method"], &after["url"]),
        (&before["method"], &before["url"])
    );

    // Flags spelled as in Postman work too, and secrets still stay out of the file.
    ok(
        &place,
        &[
            "example",
            "update",
            "Xem đơn/Được",
            "--rename",
            "Đạt",
            "--status-code",
            "201",
            "--headers",
            "X-Ra: 1",
        ],
    );
    assert_eq!(
        ok(&place, &["example", "get", "Xem đơn/Đạt"])["response"]["status"],
        201
    );
    let secret = ["Bearer s3cr3t", "-9a8b7c6d"].concat();
    let header = format!("Authorization: {secret}");
    let refused = run(
        &place,
        &[
            "example",
            "update",
            "Xem đơn/Đạt",
            "--request-header",
            &header,
        ],
    );
    let refused = refused.exits(2);
    assert!(!refused.err.contains(&secret), "{}", refused.err);
    run(
        &place,
        &[
            "folder",
            "update",
            "Cửa hàng 🛒/Đơn hàng",
            "--rename",
            "Đơn",
        ],
    )
    .exits(0);
    run(
        &place,
        &["collection", "update", "Cửa hàng 🛒", "--rename", "Quầy"],
    )
    .exits(0);
}

#[test]
fn graphql_variables_and_form_parts_are_set_and_shown() {
    let place = Place::new();
    shop(&place);
    let query = "query Q($id: ID!) { don(id: $id) { ten } }";
    ok(
        &place,
        &[
            "request",
            "update",
            "Xem đơn",
            "--body-type",
            "graphql",
            "--body",
            query,
            "--variables",
            "{\"id\": \"7\"}",
            "--operation-name",
            "Q",
        ],
    );
    let read = ok(&place, &["request", "get", "Xem đơn"]);
    assert_eq!(read["body"]["variables"], "{\"id\": \"7\"}");
    assert_eq!(read["body"]["operationName"], "Q");
    let shown = run(&place, &["request", "get", "Xem đơn"]).exits(0);
    assert!(
        shown.out.contains("\"id\": \"7\"") && shown.out.contains(query),
        "{}",
        shown.out
    );

    let wrong = run(
        &place,
        &[
            "request",
            "update",
            "Xem đơn",
            "--body-type",
            "json",
            "--variables",
            "{}",
        ],
    );
    assert!(wrong.exits(2).err.contains("GraphQL"));

    // Body type names as Postman calls them.
    ok(
        &place,
        &[
            "request",
            "update",
            "Xem đơn",
            "--body-type",
            "formdata",
            "--form",
            "a=1",
        ],
    );
    let read = ok(&place, &["request", "get", "Xem đơn"]);
    assert_eq!(read["body"]["type"], "multipart");
    let shown = run(&place, &["request", "get", "Xem đơn"]).exits(0);
    assert!(
        shown.out.contains("Form:") && shown.out.contains("a  1"),
        "{}",
        shown.out
    );
    ok(
        &place,
        &["request", "update", "Xem đơn", "--body-type", "urlencoded"],
    );
    assert_eq!(
        ok(&place, &["request", "get", "Xem đơn"])["body"]["type"],
        "form"
    );
}

fn new_request(place: &Place, name: &str, more: &[&str]) -> Value {
    let mut args = vec!["request", "create", "Cửa hàng 🛒", name];
    args.extend(more);
    ok(place, &args);
    ok(place, &["request", "get", name])
}

fn pairs(rows: &Value) -> Vec<(&str, &str)> {
    let rows = rows.as_array().unwrap().iter();
    rows.map(|row| {
        (
            row["name"].as_str().unwrap(),
            row["value"].as_str().unwrap(),
        )
    })
    .collect()
}

#[test]
fn a_name_given_twice_in_one_command_is_two_rows() {
    let place = Place::new();
    shop(&place);
    let made = new_request(
        &place,
        "Lặp",
        &[
            "--param",
            "id=1",
            "--param",
            "loại=a",
            "--param",
            "id=2",
            "-H",
            "X-A: 1",
            "-H",
            "x-a: 2",
            "-F",
            "tệp[]=a",
            "-F",
            "tệp[]=b",
        ],
    );
    let ids = [("id", "1"), ("id", "2"), ("loại", "a")];
    assert_eq!(pairs(&made["params"]), ids);
    assert_eq!(pairs(&made["headers"]), [("X-A", "1"), ("x-a", "2")]);
    assert_eq!(
        pairs(&made["body"]["form"]),
        [("tệp[]", "a"), ("tệp[]", "b")]
    );
    // A later command setting that name again replaces all the old rows.
    ok(&place, &["request", "update", "Lặp", "--param", "id=3"]);
    let after = ok(&place, &["request", "get", "Lặp"]);
    assert_eq!(pairs(&after["params"]), [("id", "3"), ("loại", "a")]);

    let parts = ["--body-type", "multipart", "-F", "x=1", "-F", "x=2"];
    let parts = new_request(&place, "Nhiều ô", &parts);
    assert_eq!(pairs(&parts["body"]["parts"]), [("x", "1"), ("x", "2")]);
}

#[test]
fn an_address_is_split_like_the_address_bar_of_the_app() {
    let place = Place::new();
    shop(&place);
    let url = "https://a.test/don/:id/dòng/:dong.json?trang=1&trống&q={{a?b}}#cuối";
    let made = new_request(&place, "Địa chỉ", &["--url", url]);
    assert_eq!(made["url"], "https://a.test/don/:id/dòng/:dong.json#cuối");
    assert_eq!(made["params"][0]["value"], "1");
    assert_eq!(made["params"][1]["value"], Value::Null);
    assert_eq!(pairs(&made["pathParams"]), [("id", ""), ("dong", "")]);

    let edit = |args: &[&str]| {
        let mut all = vec!["request", "update", "Địa chỉ"];
        all.extend(args);
        ok(&place, &all);
        ok(&place, &["request", "get", "Địa chỉ"])
    };
    edit(&["--path-param", "id=7"]);
    let moved = edit(&["--url", "{{base}}/don/:id"]);
    assert_eq!(pairs(&moved["pathParams"]), [("id", "7")]);
    assert_eq!(moved["params"].as_array().unwrap().len(), 3);
    let bare = edit(&["--url", "{{base}}/don/:id?"]);
    assert_eq!(bare["params"], json!([]));
}

#[test]
fn an_attached_file_is_found_from_where_the_command_was_typed() {
    let place = Place::new();
    shop(&place);
    std::fs::create_dir(place.path("w/ảnh")).unwrap();
    place.file("w/ảnh/bìa.png", "x");
    place.file("ngoài.txt", "y");
    let create = |name: &str, args: &[&str]| {
        let mut all = vec!["request", "create", "Cửa hàng 🛒", name, "--json"];
        all.extend(args);
        let mut command = place.command(&all);
        command.current_dir(place.path("w/ảnh"));
        let made = Ran::from(command.output().unwrap()).exits(0).json();
        ok(&place, &["request", "get", made["id"].as_str().unwrap()])["body"].clone()
    };
    let whole = create("Cả file", &["--body-type", "file", "--body", "@bìa.png"]);
    assert_eq!(whole["file"], "ảnh/bìa.png");
    let form = create(
        "Trong form",
        &["-F", "a=@bìa.png", "-F", "b=@../../ngoài.txt"],
    );
    assert_eq!(form["parts"][0]["files"][0], "ảnh/bìa.png");
    let outside = std::fs::canonicalize(place.path("ngoài.txt")).unwrap();
    assert_eq!(form["parts"][1]["files"][0], outside.to_str().unwrap());
    // A file that does not exist yet keeps the typed text.
    let later = create("Chưa có", &["--body-type", "file", "--body", "sau.png"]);
    assert_eq!(later["file"], "sau.png");
}

#[test]
fn what_an_item_cannot_hold_is_refused_instead_of_dropped() {
    let place = Place::new();
    shop(&place);
    let refused = |args: &[&str]| run(&place, args).exits(2).err;
    let socket = [
        "request",
        "create",
        "Cửa hàng 🛒",
        "Giá",
        "--type",
        "websocket",
    ];
    ok(&place, &socket);
    for flag in ["--variables", "--operation-name"] {
        let said = refused(&["request", "update", "Giá", flag, "{}"]);
        assert!(said.contains("WebSocket item has no"), "{said}");
    }
    let said = refused(&["request", "update", SEE, "--auth", "bearrer"]);
    assert!(
        said.contains("bearrer") && said.contains("oauth2"),
        "{said}"
    );
    let key = [
        "--auth",
        "apikey",
        "--auth-param",
        "key=X-Api-Key",
        "--auth-param",
        "value={{k}}",
    ];
    let mut update = vec!["request", "update", SEE];
    update.extend(key);
    ok(&place, &update);
    ok(&place, &["request", "update", SEE, "--auth", "noauth"]);
    assert_eq!(ok(&place, &["request", "get", SEE])["auth"]["type"], "none");

    for name in ["Đủ", "Thiếu"] {
        ok(&place, &["example", "create", SEE, name]);
    }
    let example = format!("{SEE}/Đủ");
    refused(&["example", "update", &example, "--rename", " "]);
    let said = refused(&["example", "update", &example, "--rename", "Thiếu"]);
    assert!(said.contains("already has an example"), "{said}");
    ok(
        &place,
        &[
            "example", "update", &example, "--rename", "Đủ", "--status", "201",
        ],
    );
    let said = refused(&["example", "update", &example, "--status", "99999"]);
    assert!(
        said.contains("from 100 to 599") && !said.contains(" is not "),
        "{said}"
    );
}

#[test]
fn commands_run_at_the_same_time_do_not_lose_each_others_work() {
    let place = Place::new();
    space::workspace(&place);
    kept(&place, &["collection", "create", "C"]).exits(0);
    kept(&place, &["env", "create", "E"]).exits(0);
    let place = &place;
    thread::scope(|all| {
        for at in 0..10 {
            all.spawn(move || kept(place, &["request", "create", "C", "Cùng tên"]).exits(0));
            all.spawn(move || {
                let ran = kept(place, &["env", "set", "E", &format!("v{at}={at}")]).exits(0);
                assert!(!ran.err.contains("history"), "{}", ran.err);
            });
        }
    });
    let requests = kept(place, &["request", "list", "--json"]).exits(0).json();
    assert_eq!(requests.as_array().unwrap().len(), 10);
    let environment = kept(place, &["env", "get", "E"]).exits(0).out;
    for at in 0..10 {
        assert!(environment.contains(&format!("v{at}")), "{environment}");
    }
}
