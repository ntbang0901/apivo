//! Running straight from the app's workspace folder, without exporting a Postman file.

mod support;

use std::fs;

use s1post_testkit::Reply;
use serde_json::{Value, json};

use support::Place;

/// A workspace with two folders, three requests and a named run configuration.
fn workspace(run: &str) -> Place {
    let place = Place::new();
    let put = |name: &str, text: &str| {
        let path = place.path(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    put("s1post.yaml", "s1post: 1\nid: w1\nname: Cửa hàng\n");
    put(
        "collections/dat-hang/collection.yaml",
        &format!("id: c1\nname: Đặt hàng 🛒\nvariables:\n  - name: vung\n    value: bac\n{run}"),
    );
    put(
        "collections/dat-hang/khach/folder.yaml",
        "id: f1\nname: Khách\norder: 1\ntags: [nhanh]\n",
    );
    for (at, (path, id, name, tags)) in [
        ("khach/xem", "r1", "Xem khách", "[]"),
        ("khach/sua", "r2", "Sửa khách", "[ghi]"),
        ("thanh-toan", "r3", "Thanh toán", "[]"),
    ]
    .into_iter()
    .enumerate()
    {
        put(
            &format!("collections/dat-hang/{path}.yaml"),
            &format!(
                "id: {id}\nname: {name}\norder: {}\ntags: {tags}\nmethod: GET\nurl: '{{{{base}}}}/{id}?vung={{{{vung}}}}&vong={{{{vong}}}}'\n",
                at + 2
            ),
        );
    }
    put(
        "environments/goc.yaml",
        &format!(
            "id: e0\nname: Gốc\nvariables:\n  - name: base\n    value: '{}'\n  - name: vung\n    value: trung\n",
            place.server.url("")
        ),
    );
    put(
        "environments/thu.yaml",
        "id: e1\nname: Thử\nextends: e0\nvariables:\n  - name: vung\n    value: nam\n  - name: khoa\n    secret: true\n",
    );
    put("vong.csv", "vong\n1\n2\n");
    place
}

fn sent(place: &Place) -> Vec<String> {
    let requests = place.server.requests();
    requests.iter().map(|one| one.target().to_owned()).collect()
}

#[test]
fn runs_a_collection_folder_with_the_environment_beside_it() {
    let place = workspace("");
    let args = ["run", "collections/dat-hang", "-e", "environments/thu.yaml"];
    let ran = place.s1post(&args).exits(0);
    assert!(ran.out.contains("Đặt hàng 🛒"), "{}", ran.out);
    // A secret variable is not in the file, so say so instead of silently sending an empty string.
    let all = ran.out + &ran.err;
    assert!(
        all.contains("secret variable \"khoa\" has no value"),
        "{all}"
    );
    let sent = sent(&place);
    assert_eq!(sent[0], "/r1?vung=nam&vong={{vong}}");
    assert_eq!(sent.len(), 3);

    let ran = place
        .s1post(&[&args[..], &["--env-var", "khoa=k"]].concat())
        .exits(0);
    assert!(!(ran.out + &ran.err).contains("has no value"));
}

#[test]
fn picks_requests_by_tag() {
    for (flags, expected) in [
        (&["--tag", "nhanh"][..], &["/r1", "/r2"][..]),
        (&["--tag", "nhanh", "--skip-tag", "ghi"], &["/r1"]),
        (&["--skip-tag", "nhanh"], &["/r3"]),
        (&["--folder", "Khách", "--skip-tag", "ghi"], &["/r1"]),
        (&["-i", "Thanh toán", "-i", "r1"], &["/r3", "/r1"]),
    ] {
        let place = workspace("");
        let args = ["run", "collections/dat-hang", "-e", "environments/goc.yaml"];
        place.s1post(&[&args[..], flags].concat()).exits(0);
        let sent = sent(&place);
        let paths: Vec<&str> = sent.iter().map(|path| &path[..3]).collect();
        assert_eq!(paths, expected, "{flags:?}");
    }
    let place = workspace("");
    let ran = place
        .s1post(&["run", "collections/dat-hang", "--tag", "lạ"])
        .exits(2);
    assert!(ran.err.contains("no request has"), "{}", ran.err);
}

const SAVED: &str = "runs:
  - name: Kiểm tra nhanh
    order: [r3, r1]
    skip: [r2]
    environment: e1
    data: vong.csv
    threads: 2
";

#[test]
fn a_saved_run_brings_its_own_choices_and_typed_flags_win() {
    let place = workspace(SAVED);
    let args = [
        "run",
        "collections/dat-hang",
        "--run",
        "Kiểm tra nhanh",
        "--report",
        "json=bao-cao.json",
    ];
    place.s1post(&args).exits(0);
    let report = place.read_json("bao-cao.json");
    let names: Vec<&Value> = report["run"]["executions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| &one["item"]["name"])
        .collect();
    let (paid, seen) = ("Thanh toán", "Xem khách");
    // Two threads run at once and the report still follows iteration order.
    assert_eq!(json!(names), json!([paid, seen, paid, seen]));
    let mut paths = sent(&place);
    paths.sort();
    assert_eq!(paths[0], "/r1?vung=nam&vong=1");
    assert_eq!(paths[3], "/r3?vung=nam&vong=2");

    let place = workspace(SAVED);
    let flags = ["-n", "1", "-e", "environments/goc.yaml", "--threads", "1"];
    place.s1post(&[&args[..], &flags].concat()).exits(0);
    assert_eq!(
        sent(&place),
        ["/r3?vung=trung&vong=1", "/r1?vung=trung&vong=1"]
    );
}

#[test]
fn a_wrong_choice_is_told_before_anything_is_sent() {
    let place = workspace(SAVED);
    place.collection(json!([support::get("A", "/a", support::PASS)]));
    fs::create_dir_all(place.path("trong")).unwrap();
    for (args, message) in [
        (
            &["run", "collections/dat-hang", "--run", "lạ"][..],
            "Kiểm tra nhanh",
        ),
        (
            &["run", "c.json", "--run", "Kiểm tra nhanh"],
            "inside an s1post workspace",
        ),
        (
            &["run", "c.json", "--tag", "a"],
            "inside an s1post workspace",
        ),
        (&["run", "trong"], "not a collection"),
    ] {
        let ran = place.s1post(args).exits(2);
        assert!(ran.err.contains(message), "{args:?}: {}", ran.err);
    }
    assert!(place.server.requests().is_empty());
}

#[test]
fn the_workspace_folder_itself_means_its_only_collection() {
    let place = workspace(SAVED);
    place
        .s1post(&["run", ".", "--run", "Kiểm tra nhanh"])
        .exits(0);
    assert_eq!(sent(&place).len(), 4);
}

#[test]
fn many_threads_report_like_one() {
    let place = Place::new();
    place.server.reply("/a", Reply::text("chào"));
    let test =
        "pm.test('vòng ' + pm.info.iteration, () => pm.expect(pm.info.iteration).to.not.equal(1));";
    place.collection(json!([
        support::get("A", "/a", test),
        support::get("B", "/b", support::PASS)
    ]));
    let counts = |threads: &str| {
        let args = [
            "run",
            "c.json",
            "-n",
            "6",
            "--threads",
            threads,
            "--report",
            "json=bao-cao.json",
        ];
        place.s1post(&args).exits(1);
        let report = place.read_json("bao-cao.json");
        let tests = report["run"]["executions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|one| {
                let first = &one["assertions"][0];
                (
                    one["cursor"]["iteration"].clone(),
                    first["assertion"].clone(),
                    first["error"].is_object(),
                )
            });
        let tests: Vec<_> = tests.collect();
        (report["run"]["stats"].clone(), tests)
    };
    assert_eq!(counts("4"), counts("1"));
}

#[test]
fn what_cannot_run_yet_is_said_not_silently_left_out() {
    let place = workspace("");
    let socket = "kind: websocket\nid: s1\nname: Giá\norder: 9\nurl: ws://a.test\n";
    fs::write(place.path("collections/dat-hang/gia.yaml"), socket).unwrap();
    let args = ["run", "collections/dat-hang", "-e", "environments/goc.yaml"];
    let ran = place.s1post(&args).exits(0);
    let all = ran.out + &ran.err;
    assert!(
        all.contains("Skipped 1 WebSocket item, which collection runs do not support yet"),
        "{all}"
    );
    assert_eq!(sent(&place).len(), 3);
}

#[test]
fn the_proxy_saved_on_a_collection_is_used_unless_the_command_picks_its_own() {
    let proxy = s1post_testkit::Server::start();
    let saved = format!(
        "settings:\n  proxy:\n    mode: custom\n    url: '{}'\n",
        proxy.url("")
    );
    let place = workspace(&saved);
    let args = ["run", "collections/dat-hang", "-e", "environments/goc.yaml"];
    place.s1post(&args).exits(0);
    assert!(sent(&place).is_empty());
    assert_eq!(proxy.requests().len(), 3);

    place
        .s1post(&[&args[..], &["--no-proxy"]].concat())
        .exits(0);
    assert_eq!(sent(&place).len(), 3);
    assert_eq!(proxy.requests().len(), 3);
}
