//! `s1post mock generate`, `list`, `get`, `stop`, `delete`, `log`, and running a `.js` file or a Postman
//! mock folder directly, with the real program.

mod support;

use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    path::PathBuf,
    process::{Child, Command, Stdio},
    time::Duration,
};

use s1post_local::{DATABASE, Db};
use serde_json::{Value, json};
use support::{Place, Ran};

const PROGRAM: &str = env!("CARGO_BIN_EXE_s1post");

fn put(place: &Place, name: &str, text: &str) {
    let path = place.path(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn workspace() -> Place {
    let place = Place::new();
    put(&place, "s1post.yaml", "s1post: 1\nid: w1\nname: Cửa hàng\n");
    put(
        &place,
        "collections/don-hang/collection.yaml",
        "id: c1\nname: Đơn hàng\n",
    );
    put(
        &place,
        "collections/don-hang/xem.yaml",
        "id: r1\nname: Xem đơn\nmethod: GET\nurl: '{{base}}/orders/:id'\nexamples:\n  - id: vd1\n    name: 200 OK\n    response:\n      status: 200\n      body: '{\"ban\":1}'\n",
    );
    place
}

fn command(place: &Place, args: &[&str]) -> Command {
    let mut command = Command::new(PROGRAM);
    command
        .args(args)
        .current_dir(place.dir.path())
        .env("S1POST_DATA", place.path("du-lieu"))
        .env("NO_PROXY", "*");
    command
}

fn s1post(place: &Place, args: &[&str]) -> Ran {
    Ran::from(command(place, args).output().unwrap())
}

fn call(port: u64, request: &str, body: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port as u16)).unwrap();
    write!(
        stream,
        "{request} HTTP/1.1\r\nHost: x\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    answer
}

/// A running `mock run`, stopped when the test ends.
struct Served {
    child: Child,
    lines: std::io::Lines<BufReader<std::process::ChildStdout>>,
    port: u64,
}

impl Served {
    fn start(place: &Place, mock: &str) -> Self {
        let args = ["mock", "run", mock, "-p", "auto", "--output", "ndjson"];
        let mut child = command(place, &args)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let listening: Value = serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap();
        let port = listening["port"].as_u64().unwrap();
        Self { child, lines, port }
    }

    /// Reads up to the line of one call, skipping lines the code printed.
    fn request(&mut self) -> Value {
        loop {
            let line = self.lines.next().unwrap().unwrap();
            let value: Value = serde_json::from_str(&line).unwrap();
            if value["type"] == "request" {
                return value;
            }
        }
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn eventually(port: u64, request: &str, wanted: &str) {
    let found = (0..200).any(|_| {
        std::thread::sleep(Duration::from_millis(50));
        call(port, request, "").contains(wanted)
    });
    assert!(found, "{wanted}");
}

#[test]
fn generate_writes_code_once_and_updates_it_until_someone_edits_it() {
    let place = workspace();
    let args = ["mock", "generate", "Đơn hàng", "--sync", "--json"];
    let made = s1post(&place, &args).exits(0).json();
    assert_eq!(made["name"], "Đơn hàng", "{made}");
    assert_eq!(made["mode"], "static");
    assert_eq!(made["updated"], false);
    let home = PathBuf::from(made["path"].as_str().unwrap());
    let code = fs::read_to_string(home.join("default.js")).unwrap();
    assert!(code.contains("// @endpoint GET /orders/:id"), "{code}");

    let again = s1post(&place, &args).exits(1);
    assert_eq!(again.out, "", "{again:?}");
    let refused: Value = serde_json::from_str(&again.err).unwrap();
    assert_eq!(refused["code"], 1);
    assert!(
        refused["error"].as_str().unwrap().contains("--update"),
        "{refused}"
    );

    let same = s1post(
        &place,
        &["mock", "generate", "--update", "Đơn hàng", "--json"],
    );
    assert_eq!(same.exits(0).json()["updated"], false);
    let source = place.path("collections/don-hang/xem.yaml");
    let text = fs::read_to_string(&source).unwrap();
    fs::write(&source, text.replace("\"ban\":1", "\"ban\":2")).unwrap();
    let update = ["mock", "generate", "--update", "Đơn hàng", "--json"];
    assert_eq!(s1post(&place, &update).exits(0).json()["updated"], true);
    let code = fs::read_to_string(home.join("default.js")).unwrap();
    assert!(code.contains("ban: 2"), "{code}");

    fs::write(home.join("default.js"), format!("{code}// của tôi\n")).unwrap();
    fs::write(&source, text.replace("\"ban\":1", "\"ban\":3")).unwrap();
    let kept = s1post(&place, &update).exits(1);
    assert!(kept.err.contains("--force"), "{kept:?}");
    assert!(
        fs::read_to_string(home.join("default.js"))
            .unwrap()
            .contains("của tôi")
    );
    s1post(
        &place,
        &["mock", "generate", "--update", "Đơn hàng", "--force"],
    )
    .exits(0);
    let code = fs::read_to_string(home.join("default.js")).unwrap();
    assert!(
        code.contains("ban: 3") && !code.contains("của tôi"),
        "{code}"
    );
}

#[test]
fn generate_reads_specs_tables_postman_files_and_writes_outside_the_workspace() {
    let place = workspace();
    put(
        &place,
        "api.yaml",
        "openapi: 3.0.0\ninfo: { title: Kho, version: '1' }\npaths:\n  /ping:\n    get:\n      responses:\n        '200': { description: '', content: { application/json: { example: { pong: true } } } }\n",
    );
    put(&place, "khach.csv", "id,ten\n1,An\n");
    put(
        &place,
        "cu.postman_collection.json",
        &json!({
            "info": { "name": "Cũ", "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json" },
            "item": [{ "name": "Chào", "request": { "method": "GET", "url": "http://x/chao" },
                "response": [{ "name": "ok", "code": 200, "body": "chào", "header": [] }] }],
        })
        .to_string(),
    );
    for (source, name, mode) in [
        ("api.yaml", "Kho", "static"),
        ("khach.csv", "khach", "stateful"),
        ("cu.postman_collection.json", "Cũ", "static"),
    ] {
        let made = s1post(&place, &["mock", "generate", source, "--json"])
            .exits(0)
            .json();
        assert_eq!(
            (made["name"].as_str(), made["mode"].as_str()),
            (Some(name), Some(mode)),
            "{made}"
        );
        assert_eq!(made["source"], source);
    }
    let cart = s1post(&place, &["mock", "generate", "--port", "4999", "--json"])
        .exits(0)
        .json();
    assert_eq!(cart["port"], 4999);

    let out = tempfile::tempdir().unwrap();
    let output = out.path().to_str().unwrap();
    let args = [
        "mock", "generate", "api.yaml", "--mode", "stateful", "--output", output, "--json",
    ];
    let made = s1post(&place, &args).exits(0).json();
    let home = PathBuf::from(made["path"].as_str().unwrap());
    assert!(
        home.starts_with(out.path()) && home.join("lib/rest.js").is_file(),
        "{made}"
    );
    let refused = s1post(&place, &args).exits(1);
    assert!(refused.err.contains("--force"), "{refused:?}");
    fs::write(home.join("het-hang.js"), "// viết tay").unwrap();
    let forced = [&args[..], &["--force"]].concat();
    s1post(&place, &forced).exits(0);
    assert!(
        home.join("het-hang.js").is_file(),
        "an added file must remain"
    );
    // A name clashing with a folder that is not a mock must not be touched.
    let own = out.path().join("src/quan-trong.txt");
    fs::create_dir_all(own.parent().unwrap()).unwrap();
    fs::write(&own, "của người dùng").unwrap();
    let named = [&forced[..], &["--name", "src"]].concat();
    let refused = s1post(&place, &named).exits(2);
    assert!(refused.err.contains("is not a mock folder"), "{refused:?}");
    assert_eq!(fs::read_to_string(&own).unwrap(), "của người dùng");
    // A folder outside the workspace runs right away too.
    let served = Served::start(&place, home.to_str().unwrap());
    assert!(call(served.port, "GET /ping", "").contains("pong"));

    let missing = s1post(&place, &["mock", "generate", "không có", "--json"]).exits(2);
    assert!(
        missing.err.contains("không có") && missing.out.is_empty(),
        "{missing:?}"
    );
}

#[cfg(unix)]
#[test]
fn list_get_and_stop_see_the_mock_that_is_running() {
    let place = workspace();
    s1post(&place, &["mock", "generate", "Đơn hàng"]).exits(0);
    let stopped = s1post(&place, &["mock", "stop", "Đơn hàng", "--json"])
        .exits(0)
        .json();
    assert_eq!(
        stopped,
        json!({ "wasRunning": false, "forced": false, "pid": null, "port": null })
    );

    let mut served = Served::start(&place, "Đơn hàng");
    assert!(call(served.port, "GET /orders/7", "").contains(r#"{"ban":1}"#));
    served.request();
    let listed = s1post(&place, &["mock", "list", "--json"]).exits(0).json();
    assert_eq!(listed[0]["running"]["port"], served.port, "{listed}");
    assert_eq!(listed[0]["running"]["inApp"], false);
    let found = s1post(&place, &["mock", "get", "Đơn hàng", "--json"])
        .exits(0)
        .json();
    assert_eq!(found["collection"], "Đơn hàng", "{found}");
    assert_eq!(
        found["scenarios"][0]["endpoints"][0],
        json!({ "method": "GET", "path": "/orders/:id" })
    );
    let shown = s1post(&place, &["mock", "get", "Đơn hàng"]).exits(0);
    assert!(shown.out.contains("GET     /orders/:id"), "{shown:?}");

    let stopped = s1post(&place, &["mock", "stop", "Đơn hàng", "--json"])
        .exits(0)
        .json();
    assert_eq!(stopped["wasRunning"], true, "{stopped}");
    assert_eq!(stopped["forced"], false);
    assert_eq!(served.child.wait().unwrap().code(), Some(0));

    // A hung process that cannot stop by itself is killed.
    let mut served = Served::start(&place, "Đơn hàng");
    let pid = served.child.id().to_string();
    assert!(
        Command::new("kill")
            .args(["-STOP", &pid])
            .status()
            .unwrap()
            .success()
    );
    let args = ["mock", "stop", "Đơn hàng", "--timeout", "1", "--json"];
    let stopped = s1post(&place, &args).exits(0).json();
    assert_eq!(stopped["forced"], true, "{stopped}");
    assert!(!served.child.wait().unwrap().success());
}

#[test]
fn a_deleted_mock_goes_to_the_trash_of_the_app_when_it_knows_the_workspace() {
    let place = workspace();
    s1post(&place, &["mock", "generate", "Đơn hàng"]).exits(0);
    let refused = s1post(&place, &["mock", "delete", "Đơn hàng"]).exits(1);
    assert!(refused.err.contains("--yes"), "{refused:?}");
    let gone = s1post(&place, &["mock", "delete", "Đơn hàng", "--yes", "--json"])
        .exits(0)
        .json();
    assert_eq!(gone, json!({ "name": "Đơn hàng", "trashed": false }));

    let data = place.path("du-lieu");
    fs::create_dir_all(&data).unwrap();
    let db = Db::open(&data.join(DATABASE)).unwrap();
    let root = place.dir.path().canonicalize().unwrap();
    db.remember_workspace("w1", "w1", root.to_str().unwrap(), "Cửa hàng")
        .unwrap();
    s1post(&place, &["mock", "generate", "Đơn hàng"]).exits(0);
    let gone = s1post(&place, &["mock", "delete", "Đơn hàng", "--json"])
        .exits(0)
        .json();
    assert_eq!(gone["trashed"], true, "{gone}");
    let trash = db.trash().unwrap();
    assert_eq!(
        (trash[0].kind.as_str(), trash[0].name.as_str()),
        ("mock", "Đơn hàng")
    );
    assert!(PathBuf::from(trash[0].origin["path"].as_str().unwrap()).exists());
}

#[test]
fn the_log_is_read_back_from_the_data_of_the_app() {
    let place = workspace();
    let data = place.path("du-lieu");
    fs::create_dir_all(&data).unwrap();
    let db = Db::open(&data.join(DATABASE)).unwrap();
    let root = place.dir.path().canonicalize().unwrap();
    db.remember_workspace("w1", "w1", root.to_str().unwrap(), "Cửa hàng")
        .unwrap();
    put(
        &place,
        "mocks/loi/mock.yaml",
        "kind: mock\nid: m9\nname: Lỗi\nanswers: code\nport: 4701\nscenarios:\n  - name: default\n    default: true\n",
    );
    put(
        &place,
        "mocks/loi/default.js",
        "module.exports = (req) => {\n  if (req.url.startsWith('/hong')) throw new Error('hỏng');\n  console.log('đã gọi', req.url);\n  return { body: 'ổn' };\n};\n",
    );
    let mut served = Served::start(&place, "Lỗi");
    call(served.port, "GET /a", "");
    served.request();
    call(served.port, "POST /hong/1", "{}");
    served.request();
    call(served.port, "GET /b", "");
    served.request();
    s1post(&place, &["mock", "stop", "Lỗi"]).exits(0);
    served.child.wait().unwrap();

    let lines = |args: &[&str]| -> Vec<Value> {
        let ran = s1post(&place, args).exits(0);
        ran.out
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    };
    let failed = lines(&[
        "mock", "log", "Lỗi", "--status", "5xx", "--since", "5m", "--json",
    ]);
    assert_eq!(failed.len(), 1, "{failed:?}");
    assert_eq!(
        (failed[0]["path"].as_str(), failed[0]["status"].as_u64()),
        (Some("/hong/1"), Some(500))
    );
    let under = lines(&[
        "mock", "log", "--path", "/HONG/*", "--method", "post", "--json",
    ]);
    assert_eq!(under.len(), 1, "{under:?}");
    let all = lines(&["mock", "log", "--limit", "2", "--json"]);
    assert_eq!(all.len(), 2);
    let told = (all[0]["kind"].as_str(), all[1]["path"].as_str());
    assert_eq!(told, (Some("script"), Some("/b")), "newest first: {all:?}");
    let shown = s1post(&place, &["mock", "log", "Lỗi"]).exits(0);
    assert!(
        shown.out.contains("đã gọi /a") && shown.out.contains("500"),
        "{shown:?}"
    );
}

#[test]
fn a_running_code_mock_prints_its_addresses_and_says_who_holds_the_busy_port() {
    let place = workspace();
    let args = ["mock", "generate", "Đơn hàng", "--mode", "stateful"];
    s1post(&place, &args).exits(0);
    let first = Served::start(&place, "Đơn hàng");
    let port = first.port.to_string();
    let args = ["mock", "run", "Đơn hàng", "-p", &port, "--no-history"];
    let refused = s1post(&place, &args).exits(2);
    assert!(refused.err.contains("is in use"), "{refused:?}");
    drop(first);

    let home = place.path("mocks/don-hang/mock.yaml");
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let busy = taken.local_addr().unwrap().port();
    let yaml = fs::read_to_string(&home).unwrap();
    let old = yaml.lines().find(|line| line.starts_with("port:")).unwrap();
    fs::write(&home, yaml.replace(old, &format!("port: {busy}"))).unwrap();
    let mut child = command(&place, &["mock", "run", "Đơn hàng", "--no-history"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let opening = lines.next().unwrap().unwrap();
    let port: u64 = opening.rsplit(':').next().unwrap().parse().unwrap();
    let address = lines.next().unwrap().unwrap();
    assert!(
        address.contains("/orders/:id  (default.js:"),
        "{opening} {address}"
    );
    assert!(call(port, "GET /missing", "").contains("404"));
    s1post(&place, &["mock", "stop", "Đơn hàng"]).exits(0);
    let last = lines.map(Result::unwrap).last().unwrap();
    assert!(last.contains("Calls: 1, of which 1 returned 404"), "{last}");
    let mut complained = String::new();
    let mut stderr = child.stderr.take().unwrap();
    stderr.read_to_string(&mut complained).unwrap();
    child.wait().unwrap();
    let busy = format!("port {busy} is in use");
    assert!(
        complained.contains(&busy) && !complained.contains("by by"),
        "{complained}"
    );
}

#[test]
fn a_script_file_and_a_postman_folder_run_without_being_imported() {
    let place = workspace();
    let loose = tempfile::tempdir().unwrap();
    let script = loose.path().join("thu.js");
    fs::create_dir_all(loose.path().join("lib")).unwrap();
    fs::write(
        loose.path().join("lib/chao.js"),
        "module.exports = require('./lời chào.vi').chao;\n",
    )
    .unwrap();
    fs::write(
        loose.path().join("lib/lời chào.vi.js"),
        "exports.chao = 'xin chào';\n",
    )
    .unwrap();
    fs::write(
        &script,
        "const chao = require('./lib/chao');\nmodule.exports = () => ({ body: chao });\n",
    )
    .unwrap();
    let served = Served::start(&place, script.to_str().unwrap());
    assert!(call(served.port, "GET /", "").contains("xin chào"));
    fs::write(&script, "module.exports = () => ({ body: 'tạm biệt' });\n").unwrap();
    eventually(served.port, "GET /", "tạm biệt");
    drop(served);

    let postman = loose.path().join("postman/mocks/cu");
    fs::create_dir_all(postman.join("data")).unwrap();
    fs::write(
        postman.join("config.yaml"),
        "name: Cũ\nport: 4700\nmockSrc: default.js\n",
    )
    .unwrap();
    fs::write(
        postman.join("default.js"),
        "const all = require('./data/a.json');\nmodule.exports = () => ({ body: all });\n",
    )
    .unwrap();
    fs::write(postman.join("data/a.json"), r#"["từ Postman"]"#).unwrap();
    let served = Served::start(&place, postman.to_str().unwrap());
    assert!(call(served.port, "GET /", "").contains("từ Postman"));
    fs::write(postman.join("data/a.json"), r#"["đã đổi"]"#).unwrap();
    eventually(served.port, "GET /", "đã đổi");
    assert!(
        !place.path("mocks").exists(),
        "a trial run must not add a mock to the workspace"
    );
}

fn shop_dataset(place: &Place, path: &str) {
    put(place, "khach.csv", "id,ten\n1,An\n2,Bình\n");
    put(
        place,
        "datasets/cua-hang.yaml",
        &format!(
            "kind: dataset\nid: d1\nname: Kho khách\nsources:\n  - id: n1\n    name: khach\n    path: {path}\n"
        ),
    );
}

#[test]
fn generate_takes_a_dataset_by_name_or_file_and_the_mock_can_query_it() {
    let place = workspace();
    shop_dataset(&place, "khach.csv");
    let made = s1post(&place, &["mock", "generate", "Kho khách", "--json"])
        .exits(0)
        .json();
    assert_eq!(
        (made["source"].as_str(), made["mode"].as_str()),
        (Some("d1"), Some("stateful"))
    );
    let served = Served::start(&place, "Kho khách");
    assert!(call(served.port, "GET /khach/2", "").contains("Bình"));
    drop(served);

    let args = [
        "mock",
        "generate",
        "datasets/cua-hang.yaml",
        "--name",
        "Theo file",
        "--json",
    ];
    assert_eq!(s1post(&place, &args).exits(0).json()["source"], "d1");

    // Hand-written code queries the workspace dataset, or the file given with --dataset.
    put(
        &place,
        "mocks/hoi/mock.yaml",
        "kind: mock\nid: m8\nname: Hỏi\nanswers: code\nport: 4702\nscenarios:\n  - name: default\n    default: true\n",
    );
    put(
        &place,
        "mocks/hoi/default.js",
        "module.exports = async () => {\n  const found = await pm.datasets('d1').executeQuery('SELECT ten FROM khach WHERE id = 1');\n  return { body: (await found.toArray())[0].ten };\n};\n",
    );
    let served = Served::start(&place, "Hỏi");
    assert!(call(served.port, "GET /", "").ends_with("An"));
    drop(served);
}

#[test]
fn a_file_outside_the_workspace_named_in_a_mock_needs_to_be_allowed() {
    let place = workspace();
    let outside = tempfile::tempdir().unwrap();
    let private = outside.path().join("rieng.csv");
    fs::write(&private, "id,mat\n1,chi-rieng-may-nay\n").unwrap();
    // The person typing the command points straight at the file, so it can be read.
    let typed = private.to_str().unwrap();
    s1post(&place, &["mock", "generate", typed, "--name", "Ngoài"]).exits(0);
    let update = ["mock", "generate", "--update", "Ngoài"];
    let refused = s1post(&place, &update).exits(2);
    assert!(refused.err.contains("--allow-outside-files"), "{refused:?}");
    let allowed = [
        "mock",
        "generate",
        "--update",
        "Ngoài",
        "--allow-outside-files",
    ];
    s1post(&place, &allowed).exits(0);

    // A dataset source outside the workspace follows the rule of `s1post run`.
    shop_dataset(&place, typed);
    let refused = s1post(&place, &["mock", "generate", "Kho khách"]).exits(2);
    assert!(refused.err.contains("--allow-outside-files"), "{refused:?}");
    let args = ["mock", "generate", "Kho khách", "--allow-outside-files"];
    s1post(&place, &args).exits(0);
}

#[test]
fn follow_prints_the_calls_that_arrive_later() {
    let place = workspace();
    let data = place.path("du-lieu");
    fs::create_dir_all(&data).unwrap();
    let db = Db::open(&data.join(DATABASE)).unwrap();
    let root = place.dir.path().canonicalize().unwrap();
    db.remember_workspace("w1", "w1", root.to_str().unwrap(), "Cửa hàng")
        .unwrap();
    s1post(&place, &["mock", "generate", "Đơn hàng"]).exits(0);
    let mut served = Served::start(&place, "Đơn hàng");
    call(served.port, "GET /orders/truoc", "");
    served.request();

    let mut following = command(&place, &["mock", "log", "Đơn hàng", "--follow", "--json"])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let (heard, lines) = std::sync::mpsc::channel();
    let out = BufReader::new(following.stdout.take().unwrap());
    std::thread::spawn(move || {
        for line in out.lines().map_while(Result::ok) {
            let _ = heard.send(serde_json::from_str::<Value>(&line).unwrap());
        }
    });
    let next = || {
        let line = lines.recv_timeout(Duration::from_secs(30)).unwrap();
        line["path"].as_str().unwrap().to_owned()
    };
    assert_eq!(next(), "/orders/truoc");
    call(served.port, "GET /orders/sau", "");
    served.request();
    assert_eq!(next(), "/orders/sau");
    // Printed lines are not printed again.
    assert!(lines.recv_timeout(Duration::from_secs(2)).is_err());
    following.kill().unwrap();
    following.wait().unwrap();
}

#[test]
fn two_datasets_of_one_name_are_told_apart_by_id() {
    let place = workspace();
    shop_dataset(&place, "khach.csv");
    put(&place, "hang.csv", "id,ten\n1,Táo\n");
    put(
        &place,
        "datasets/cua-hang-2.yaml",
        "kind: dataset\nid: d2\nname: Kho khách\nsources:\n  - id: n2\n    name: hang\n    path: hang.csv\n",
    );
    let refused = s1post(&place, &["mock", "generate", "Kho khách"]).exits(2);
    assert!(refused.err.contains("several datasets"), "{refused:?}");
    for id in ["d1", "d2"] {
        let args = ["mock", "generate", id, "--name", id, "--json"];
        assert_eq!(s1post(&place, &args).exits(0).json()["source"], id);
    }
}
