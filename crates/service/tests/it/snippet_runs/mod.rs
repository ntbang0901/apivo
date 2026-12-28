//! Really runs generated code and compares it with what the app sends for the same request.
//!
//! Languages this machine lacks are skipped and named.

mod cases;
mod compare;
mod languages;

use std::{fs, path::Path};

use cases::Case;
use compare::Meaning;
use languages::Language;
use s1post_testkit::{Reply, Server};
use serde_json::json;

use crate::support::Bench;

fn server() -> Server {
    let server = Server::start();
    let challenge = "Digest realm=\"kho\", nonce=\"abc\", qop=\"auth\", algorithm=MD5";
    server.reply(
        "/digest",
        Reply::new(401).header("WWW-Authenticate", challenge),
    );
    server.reply("/digest", Reply::new(200));
    server.reply("/chuyen", Reply::new(302).header("Location", "/toi"));
    server
}

/// The last request the server got when the app sent.
async fn sent_by_app(case: &Case) -> Meaning {
    let server = server();
    let bench = Bench::new().await;
    cases::write_files(&bench.root());
    let report = bench.send(case.request(&server.url(""))).await;
    assert_eq!(report["state"], "answered", "{}: {report}", case.name);
    Meaning::of(server.requests().last().unwrap())
}

async fn sent_by_code(
    case: &Case,
    language: &Language,
    work: &Path,
) -> Result<Option<Meaning>, String> {
    let server = server();
    let bench = Bench::new().await;
    cases::write_files(&bench.root());
    let params = json!({
        "request": case.request(&server.url("")),
        "target": language.id, "resolve": true, "secrets": true,
    });
    let view = bench.call("snippet.create", params).await;
    let code = view["code"].as_str().unwrap();
    fs::create_dir_all(work).unwrap();
    // Not following redirects only differs when the server redirects.
    let is_warned = |note: &&serde_json::Value| match note["gap"].as_str() {
        Some("redirects") => case.name == "follow",
        Some(_) => true,
        None => note["kind"] == "loginUnsupported",
    };
    if let Some(note) = view["notes"].as_array().unwrap().iter().find(is_warned) {
        println!(
            "{} không gửi được \"{}\", app có báo: {note}",
            language.id, case.name
        );
        return Ok(None);
    }
    language
        .run(code, work, &bench.root())
        .map_err(|error| format!("{error}\n{code}"))?;
    let requests = server.requests();
    let last = requests
        .last()
        .ok_or_else(|| format!("không gửi gì\n{code}"))?;
    Ok(Some(Meaning::of(last)))
}

async fn check(id: &str) {
    let language = languages::find(id);
    let work = tempfile::tempdir().unwrap();
    if !language.is_here(work.path()) {
        println!(
            "bỏ qua {id}: máy này không có {} hoặc thư viện của nó",
            language.tool
        );
        return;
    }
    let mut wrong = vec![];
    for case in cases::all() {
        if language.cannot.contains(&case.name) {
            continue;
        }
        let expected = sent_by_app(&case).await;
        match sent_by_code(&case, &language, &work.path().join(id)).await {
            Ok(None) => {}
            Ok(Some(got)) if got == expected => {}
            Ok(Some(got)) => wrong.push(format!(
                "{}:\n  app  {expected:?}\n  code {got:?}",
                case.name
            )),
            Err(error) => wrong.push(format!("{}: {error}", case.name)),
        }
    }
    assert!(wrong.is_empty(), "{id}\n{}", wrong.join("\n\n"));
}

macro_rules! languages {
    ($($name:ident $id:literal)*) => {$(
        #[tokio::test(flavor = "multi_thread")]
        async fn $name() {
            check($id).await;
        }
    )*};
}

languages! {
    curl "curl"
    csharp_rest_sharp "csharp-restsharp"
    dart_dio "dart-dio"
    dart_http "dart-http"
    javascript_jquery "js-jquery"
    javascript_xhr "js-xhr"
    ocaml_cohttp "ocaml-cohttp"
    php_guzzle "php-guzzle"
    php_http_request2 "php-http-request2"
    php_pecl_http "php-pecl-http"
    rust_reqwest "rust-reqwest"
    httpie "httpie"
    wget "wget"
    s1post "s1post"
    c_libcurl "c-libcurl"
    go "go"
    csharp_http_client "csharp-httpclient"
    java_net_http "java-net-http"
    java_okhttp "java-okhttp"
    java_unirest "java-unirest"
    kotlin_okhttp "kotlin-okhttp"
    javascript_fetch "js-fetch"
    node_fetch "node-fetch"
    node_axios "node-axios"
    node_https "node-https"
    node_request "node-request"
    node_unirest "node-unirest"
    objective_c "objc-nsurlsession"
    php_curl "php-curl"
    powershell "powershell"
    python_http_client "python-http-client"
    python_httpx "python-httpx"
    python_requests "python-requests"
    r_httr "r-httr"
    r_rcurl "r-rcurl"
    ruby "ruby-net-http"
    swift "swift-urlsession"
}

/// Options changing how curl runs: the command pasted into `sh` must still send correctly.
#[tokio::test(flavor = "multi_thread")]
async fn curl_keeps_the_method_across_a_redirect_when_asked() {
    let language = languages::find("curl");
    let work = tempfile::tempdir().unwrap();
    if !language.is_here(work.path()) {
        println!("bỏ qua: máy này không có curl");
        return;
    }
    let server = server();
    let bench = Bench::new().await;
    let request = json!({ "doc": {
        "name": "Nháp", "method": "POST", "url": server.url("/chuyen"),
        "body": { "type": "text", "text": "giá 5$ 100% 'một' \"hai\"\ndòng 2" },
    } });
    let params = json!({
        "request": request, "target": "curl", "resolve": true, "secrets": true,
        "options": { "keepMethod": true, "silent": true, "followRedirects": "on" },
    });
    let view = bench.call("snippet.create", params).await;
    let code = view["code"].as_str().unwrap();
    assert!(
        code.starts_with("curl --silent --location --post301 "),
        "{code}"
    );
    language.run(code, work.path(), &bench.root()).unwrap();
    let requests = server.requests();
    let last = requests.last().unwrap();
    assert_eq!((last.method(), last.target()), ("POST", "/toi"));
    assert_eq!(last.text(), "giá 5$ 100% 'một' \"hai\"\ndòng 2");
}
