//! Importing from a Git repository: choose branch and directory. The repository here is a bare
//! directory on this machine.

use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    path::Path,
    process::{Command, Stdio},
    thread,
};

use serde_json::{Value, json};

use crate::{git::git, support::Bench};

/// The repository has an empty `main` branch and `tinh-nang/moi` holding a cURL command in `api`.
fn shared(bench: &Bench) -> String {
    let dir = bench.dir().join("chung");
    let config = bench.dir().join("gitconfig");
    fs::write(&config, "[user]\nname = a\nemail = a@a.test\n").unwrap();
    fs::create_dir(&dir).unwrap();
    let run = |args: &[&str]| git(&dir, &config, args);
    run(&["init", "--quiet", "--initial-branch=main"]);
    run(&["commit", "--quiet", "--allow-empty", "-m", "một"]);
    run(&["switch", "--quiet", "--create", "tinh-nang/moi"]);
    fs::create_dir(dir.join("api")).unwrap();
    fs::write(dir.join("api/đơn hàng.sh"), "curl https://a.test/don").unwrap();
    fs::write(dir.join("khác.sh"), "curl https://a.test/khac").unwrap();
    run(&["add", "."]);
    run(&["commit", "--quiet", "-m", "hai"]);
    run(&["switch", "--quiet", "main"]);
    format!("file://{}", dir.display())
}

async fn address(bench: &Bench, text: &str) -> Value {
    bench.call("import.address", json!({ "text": text })).await
}

#[tokio::test]
async fn a_branch_and_a_folder_can_be_chosen_before_reading_a_repository() {
    let bench = Bench::new().await;
    let url = shared(&bench);
    assert_eq!(
        address(&bench, &url).await,
        json!({ "branch": "", "folder": "" })
    );
    assert_eq!(
        address(&bench, "https://github.com/a/b/tree/dev/x").await,
        json!({ "branch": "dev", "folder": "x" })
    );
    assert_eq!(address(&bench, "curl https://a.test").await, Value::Null);

    let found = bench.call("import.branches", json!({ "text": url })).await;
    assert_eq!(found["default"], "main");
    assert_eq!(found["branches"], json!(["main", "tinh-nang/moi"]));

    let source =
        json!({ "type": "text", "text": url, "branch": "tinh-nang/moi", "folder": "/api/" });
    let plan = bench
        .call("import.read", json!({ "id": "lần", "sources": [source] }))
        .await;
    let files = plan["files"].as_array().unwrap();
    assert_eq!(files.len(), 1, "{plan}");
    assert!(
        files[0]["name"].as_str().unwrap().ends_with("đơn hàng.sh"),
        "{plan}"
    );

    for (branch, folder, told) in [
        ("không-có", "", "không có nhánh này"),
        ("tinh-nang/moi", "../x", "không hợp lệ"),
        ("tinh-nang/moi", "không-có", "không có thư mục"),
    ] {
        let source = json!({ "type": "text", "text": url, "branch": branch, "folder": folder });
        let params = json!({ "id": "hỏng", "sources": [source] });
        let plan = bench.call("import.read", params).await;
        assert!(plan.to_string().contains(told), "{branch} {folder}: {plan}");
    }
}

/// A self-hosted Git server at `/nhom/kho`: a browser sees a page, git can clone.
fn self_hosted(repos: std::path::PathBuf) -> String {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = server.local_addr().unwrap();
    thread::spawn(move || {
        for socket in server.incoming() {
            let repos = repos.clone();
            thread::spawn(move || serve(socket.unwrap(), &repos));
        }
    });
    format!("http://{address}/nhom/kho")
}

fn serve(mut socket: TcpStream, repos: &Path) {
    let mut asked = BufReader::new(socket.try_clone().unwrap());
    let mut head = String::new();
    while asked.read_line(&mut head).unwrap() > 2 {}
    let header = |name: &str| {
        let lines = head.lines().filter_map(|line| line.split_once(": "));
        let mut found = lines.filter(|(known, _)| known.eq_ignore_ascii_case(name));
        found.next().map_or("", |(_, value)| value)
    };
    let mut body = vec![0; header("Content-Length").parse().unwrap_or(0)];
    asked.read_exact(&mut body).unwrap();
    let mut words = head.split(' ');
    let (method, target) = (words.next().unwrap(), words.next().unwrap());
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let reply = if path == "/nhom/tron" {
        b"Content-Type: text/html\r\n\r\n<!DOCTYPE html><title>Code</title>".to_vec()
    } else if path == "/nhom/kho" {
        b"Content-Type: text/html\r\n\r\n<!DOCTYPE html><meta content=\"GitLab\">Sign in".to_vec()
    } else {
        let mut backend = Command::new("git")
            .arg("http-backend")
            .env("GIT_PROJECT_ROOT", repos)
            .env("GIT_HTTP_EXPORT_ALL", "1")
            .env("REQUEST_METHOD", method)
            .env("PATH_INFO", path)
            .env("QUERY_STRING", query)
            .env("CONTENT_TYPE", header("Content-Type"))
            .env("CONTENT_LENGTH", body.len().to_string())
            .env("HTTP_CONTENT_ENCODING", header("Content-Encoding"))
            .env("GIT_PROTOCOL", header("Git-Protocol"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        backend.stdin.take().unwrap().write_all(&body).unwrap();
        backend.wait_with_output().unwrap().stdout
    };
    socket
        .write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n")
        .unwrap();
    socket.write_all(&reply).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_project_page_of_a_self_hosted_server_is_read_as_its_repository() {
    let bench = Bench::new().await;
    shared(&bench);
    let config = bench.dir().join("gitconfig");
    let repos = bench.dir().join("may-chu");
    fs::create_dir_all(repos.join("nhom")).unwrap();
    let run = |dir: &Path, args: &[&str]| git(dir, &config, args);
    let source = bench.dir().join("chung");
    run(&source, &["switch", "--quiet", "tinh-nang/moi"]);
    run(
        &bench.dir(),
        &["clone", "--quiet", "--bare", "chung", "may-chu/nhom/kho"],
    );
    let url = self_hosted(repos);

    let sources = json!([{ "type": "text", "text": url }]);
    let plan = bench
        .call("import.read", json!({ "id": "lần", "sources": sources }))
        .await;
    let names: Vec<&str> = plan["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|file| file["name"].as_str())
        .collect();
    assert_eq!(names.len(), 2, "{plan}");
    assert!(
        names.iter().any(|name| name.ends_with("đơn hàng.sh")),
        "{plan}"
    );
}

/// A self-hosted server can have any name, so the app has to ask it through git to offer branches.
#[tokio::test(flavor = "multi_thread")]
async fn any_git_server_lists_its_branches_and_gives_the_chosen_one() {
    let bench = Bench::new().await;
    shared(&bench);
    let config = bench.dir().join("gitconfig");
    let repos = bench.dir().join("may-chu");
    fs::create_dir_all(repos.join("nhom")).unwrap();
    git(
        &bench.dir(),
        &config,
        &["clone", "--quiet", "--bare", "chung", "may-chu/nhom/tron"],
    );
    let url = self_hosted(repos).replace("/nhom/kho", "/nhom/tron");

    assert_eq!(address(&bench, &url).await, Value::Null);
    let found = bench.call("import.probe", json!({ "text": url })).await;
    assert_eq!(
        found["branches"],
        json!(["main", "tinh-nang/moi"]),
        "{found}"
    );
    for not_a_repo in [
        url.replace("tron", "khong-co"),
        format!("{url}?ref=main"),
        format!("{url}/openapi.json"),
        "curl https://a.test".into(),
    ] {
        let found = bench
            .call("import.probe", json!({ "text": not_a_repo }))
            .await;
        assert_eq!(found, Value::Null, "{not_a_repo}");
    }

    let source = json!({ "type": "text", "text": url, "branch": "tinh-nang/moi", "folder": "api" });
    let plan = bench
        .call("import.read", json!({ "id": "lần", "sources": [source] }))
        .await;
    let files = plan["files"].as_array().unwrap();
    assert_eq!(files.len(), 1, "{plan}");
    let name = files[0]["name"].as_str().unwrap();
    assert!(name.ends_with("đơn hàng.sh"), "{plan}");
}
