//! `s1post mock run` and `s1post run --use-mock` against the real program.

mod support;

use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    process::{Command, Stdio},
};

use s1post_local::{DATABASE, Db};
use serde_json::Value;
use support::{Place, Ran};

const PROGRAM: &str = env!("CARGO_BIN_EXE_s1post");

fn workspace() -> Place {
    let place = Place::new();
    let put = |name: &str, text: &str| {
        let path = place.path(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    put("s1post.yaml", "s1post: 1\nid: w1\nname: Cửa hàng\n");
    put(
        "collections/don-hang/collection.yaml",
        "id: c1\nname: Đơn hàng\n",
    );
    put(
        "collections/don-hang/xem.yaml",
        "id: r1\nname: Xem đơn\nmethod: GET\nurl: '{{base}}/don/:ma'\nexamples:\n  - id: vd1\n    name: 200 OK\n    response:\n      status: 200\n      body: '{\"ma\":\"{{ma}}\",\"tu\":\"mock\"}'\n",
    );
    put(
        "environments/that.yaml",
        &format!(
            "id: e1\nname: Thật\nvariables:\n  - name: base\n    value: '{}'\n",
            place.server.url("/v1")
        ),
    );
    put(
        "mocks/don-hang/mock.yaml",
        "kind: mock\nid: m1\nname: Mock đơn hàng\ncollection: c1\nport: 4700\nscenarios:\n  - name: mac-dinh\n    default: true\n  - name: hong\n    faults:\n      status: 503\n",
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

fn call(port: u64, path: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port as u16)).unwrap();
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    answer
}

#[cfg(unix)]
#[test]
fn a_mock_serves_prints_each_call_and_stops_on_ctrl_c() {
    let place = workspace();
    let args = [
        "mock",
        "run",
        "mocks/don-hang",
        "-p",
        "auto",
        "--output",
        "ndjson",
    ];
    let mut child = command(&place, &args)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let mut next = || -> Value { serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap() };
    let listening = next();
    assert_eq!(listening["type"], "listening");
    assert_eq!(listening["endpoints"][0]["method"], "GET");
    let port = listening["port"].as_u64().unwrap();
    assert!(call(port, "/don/7").contains(r#"{"ma":"7","tu":"mock"}"#));
    let request = next();
    assert_eq!(request["type"], "request");
    assert_eq!(request["status"], 200);
    assert!(request.get("detail").is_none());

    // Editing an example in the file takes effect on the running mock.
    let file = place.path("collections/don-hang/xem.yaml");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, text.replace("\"mock\"", "\"mới\"")).unwrap();
    let changed = (0..100).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(50));
        let answer = call(port, "/don/8");
        next();
        answer.contains("mới")
    });
    assert!(changed);

    let id = child.id().to_string();
    assert!(
        Command::new("kill")
            .args(["-INT", &id])
            .status()
            .unwrap()
            .success()
    );
    assert_eq!(next()["type"], "summary");
    assert_eq!(child.wait().unwrap().code(), Some(0));
}

#[test]
fn a_busy_port_asked_for_by_number_is_an_error() {
    let place = workspace();
    let taken = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = taken.local_addr().unwrap().port().to_string();
    let args = ["mock", "run", "Mock đơn hàng", "-p", &port, "--no-history"];
    let ran = Ran::from(command(&place, &args).output().unwrap()).exits(2);
    assert!(ran.err.contains(&port), "{ran:?}");
}

#[test]
fn a_run_can_use_a_mock_instead_of_the_real_server() {
    let place = workspace();
    let args = [
        "run",
        "collections/don-hang",
        "-e",
        "environments/that.yaml",
        "--use-mock",
        "{{base}} Mock đơn hàng",
        "--verbose",
    ];
    let ran = Ran::from(command(&place, &args).output().unwrap()).exits(0);
    assert!(
        ran.out.contains(r#""tu": "mock""#) || ran.out.contains(r#""tu":"mock""#),
        "{ran:?}"
    );
    assert!(place.server.requests().is_empty());

    // A variable name with spaces still makes a URL.
    let file = place.path("collections/don-hang/xem.yaml");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, text.replace("{{base}}", "{{địa chỉ}}")).unwrap();
    let spaced = [
        "run",
        "collections/don-hang",
        "--env-var",
        "địa chỉ=https://api.invalid/v1",
        "--use-mock",
        "{{địa chỉ}} Mock đơn hàng",
        "--verbose",
    ];
    let ran = Ran::from(command(&place, &spaced).output().unwrap()).exits(0);
    assert!(ran.out.contains("mock"), "{ran:?}");
    fs::write(&file, text).unwrap();

    let broken = [
        "run",
        "collections/don-hang",
        "-e",
        "environments/that.yaml",
        "--use-mock",
        "{{base}} Mock đơn hàng hong",
        "--verbose",
    ];
    let ran = Ran::from(command(&place, &broken).output().unwrap()).exits(0);
    assert!(ran.out.contains("503"), "{ran:?}");

    let unknown = ["run", "collections/don-hang", "--use-mock", "{{base}} Khác"];
    let ran = Ran::from(command(&place, &unknown).output().unwrap()).exits(2);
    assert!(ran.err.contains("Mock đơn hàng"), "{ran:?}");
}

/// Once the app has opened this workspace, calls to a command line mock can be reviewed in the app, thanks to
/// a header pointing at the right log line.
#[cfg(unix)]
#[test]
fn an_answer_points_at_its_line_in_the_history_the_app_reads() {
    let place = workspace();
    let data = place.path("du-lieu");
    fs::create_dir_all(&data).unwrap();
    let db = Db::open(&data.join(DATABASE)).unwrap();
    let root = place.dir.path().canonicalize().unwrap();
    db.remember_workspace("w1", "w1", root.to_str().unwrap(), "Cửa hàng")
        .unwrap();

    let args = [
        "mock",
        "run",
        "mocks/don-hang",
        "-p",
        "auto",
        "--output",
        "ndjson",
    ];
    let mut child = command(&place, &args)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let mut next = || -> Value { serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap() };
    let port = next()["port"].as_u64().unwrap();
    let answer = call(port, "/don/7");
    let id = child.id().to_string();
    let stopped = Command::new("kill").args(["-INT", &id]).status().unwrap();
    assert!(stopped.success());
    child.wait().unwrap();

    let runs = db.mock_runs("w1", Some("m1")).unwrap();
    assert_eq!(runs.len(), 1);
    let marked = format!("x-s1post-mock: {}-1", runs[0].id);
    assert!(answer.to_lowercase().contains(&marked), "{answer}");
    let row = db.mock_call(runs[0].id, 1).unwrap().unwrap();
    assert_eq!((row.status, row.path.as_str()), (200, "/don/7"));
}
