use s1post_store::{BodyKind, PartKind};
use s1post_testkit::{Reply, Server};
use serde_json::json;

use crate::testing::*;

const API: &str = include_str!("../../tests/fixtures/http/api.http");

fn folder() -> Files {
    Files::new(&[
        ("api.http", API),
        (
            "check.js",
            include_str!("../../tests/fixtures/http/check.js"),
        ),
        (
            "body.json",
            include_str!("../../tests/fixtures/http/body.json"),
        ),
        (".env", include_str!("../../tests/fixtures/http/.env")),
        (
            "http-client.env.json",
            include_str!("../../tests/fixtures/http/http-client.env.json"),
        ),
        (
            "http-client.private.env.json",
            include_str!("../../tests/fixtures/http/http-client.private.env.json"),
        ),
    ])
}

#[test]
fn requests_variables_and_environments_come_from_the_files() {
    let bundle = folder().read("api.http", "api.http").unwrap();
    assert_eq!(
        places(&bundle),
        [
            "api",
            "api / login",
            "api / orders",
            "api / {{base}}/form",
            "api / Nhiều phần",
            "api / Từ file",
            "api / {{base}}/graphql",
            "api / /health",
        ]
    );
    assert_eq!(
        collection_variables(&bundle),
        [
            "base={{host}}/api",
            "trace=7",
            "version=v1",
            "API_USER*=lan",
            "apiKey*=khoa-viet-thang-trong-file-23",
        ]
    );
    let names: Vec<_> = bundle.environments.iter().map(|one| &one.name).collect();
    assert_eq!(names, ["dev", "prod"]);
    assert_eq!(
        variables(&bundle.environments[0].variables),
        [
            "password*=mat-khau-rieng-tu-61",
            "host=__BASE__",
            "debug=true"
        ]
    );

    let login = request(&bundle, "login");
    assert_eq!(login.method, "POST");
    assert_eq!(login.settings.follow_redirects, Some(false));
    assert_eq!(login.settings.timeout_ms, Some(30_000));
    assert_eq!(login.headers[1].value.as_deref(), Some("{{$guid}}"));
    assert!(login.body.text.contains("\"user\": \"{{API_USER}}\""));
    let orders = request(&bundle, "orders");
    assert_eq!(orders.url, "{{base}}/orders");
    assert_eq!(orders.params.len(), 2);
    let token = orders.headers[0].value.as_deref().unwrap();
    assert!(
        token.starts_with("Bearer {{$response('login #")
            && token.ends_with("', '$.token', 'auto')}}"),
        "{token}"
    );
    assert!(
        orders
            .scripts
            .before_request
            .contains("pm.variables.set(\"page\", \"2\")")
    );
    assert!(orders.scripts.after_response.contains("pm.test(\"có đơn\""));
    let form = request(&bundle, "{{base}}/form");
    assert_eq!(form.body.form[0].value.as_deref(), Some("cà phê"));
    assert_eq!(form.body.form[1].value.as_deref(), Some("{{?code}}"));
    assert_eq!(form.settings.use_cookies, Some(false));
    let upload = request(&bundle, "Nhiều phần");
    assert_eq!(upload.body.parts[0].value, "dòng một\ndòng hai");
    assert_eq!(upload.body.parts[1].kind, PartKind::File);
    assert_eq!(upload.body.parts[1].files, ["./a.png"]);
    assert!(upload.headers.is_empty());
    assert_eq!(request(&bundle, "Từ file").body.text, "{\"nhap\": true}\n");
    let graphql = request(&bundle, "{{base}}/graphql");
    assert_eq!(graphql.body.kind, BodyKind::GraphQl);
    assert_eq!(graphql.body.variables, "{\"a\": 1}");
    assert_eq!(request(&bundle, "/health").url, "http://kho.test/health");

    let notes = notes(&bundle).join("\n");
    for words in [
        "localhost:5000: gRPC requests cannot be imported yet",
        "{{$aadToken}}",
        "{{login.response.body.//token}}",
        "a >> line writing the response to a file",
        "dev: Security is not a variable",
    ] {
        assert!(notes.contains(words), "{words}: {notes}");
    }
    for secret in ["mat-khau-rieng-tu-61", "khoa-viet-thang-trong-file-23"] {
        assert!(!written(&bundle).contains(secret), "{secret}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_chained_requests_run_with_their_tests() {
    let server = Server::start();
    server.reply("/api/login", Reply::json(&json!({ "token": "phien-http" })));
    server.reply("/api/orders", Reply::json(&json!({ "items": [1] })));
    let mut bundle = folder().read("api.http", "api.http").unwrap();
    bundle.collections[0].children.truncate(2);
    let results = run(&bundle, &server).await;
    assert_eq!(results, ["+mã 200", "+có đơn"]);
    let sent = &server.requests()[1];
    assert_eq!(sent.header("Authorization"), Some("Bearer phien-http"));
    assert_eq!(sent.header("X-Saved"), Some("phien-http"));
    assert!(sent.line.contains("page=2&trace=7"), "{}", sent.line);
}

#[test]
fn pasted_requests_and_lone_environment_files_are_recognized() {
    assert_eq!(
        format_of("", b"# x\nGET https://a.test\n"),
        Some("http-file")
    );
    assert_eq!(
        format_of("", b"POST {{host}}/a HTTP/1.1\n\n{}"),
        Some("http-file")
    );
    assert_ne!(format_of("", b"curl https://a.test"), Some("http-file"));
    assert_ne!(format_of("", b"TOKEN=abc"), Some("http-file"));
    let private = read("http-client.private.env.json", br#"{"dev": {"a": "b"}}"#).unwrap();
    assert_eq!(variables(&private.environments[0].variables), ["a*=b"]);
    assert!(
        read("x.http", b"@a = 1\n")
            .unwrap_err()
            .message
            .contains("no request found")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn rest_client_random_ranges_and_local_dates_are_sent_like_before() {
    let server = Server::start();
    let text = format!(
        "@host = {}\n\nGET {{{{host}}}}/dice?a={{{{$randomInt 5 6}}}}&b={{{{$randomInt -3 -2}}}}\n\
         X-At: {{{{$localDatetime iso8601}}}}\n\n\
         > {{%\nclient.test(\"ok\", () => client.assert(true));\n%}}\n",
        server.url("")
    );
    let bundle = read("x.http", text.as_bytes()).unwrap();
    assert_eq!(notes(&bundle), Vec::<String>::new());
    assert_eq!(run(&bundle, &server).await, ["+ok"]);
    let sent = &server.requests()[0];
    assert_eq!(sent.target(), "/dice?a=5&b=-3");
    let at = sent.header("X-At").unwrap();
    assert!(at.len() == 25 && at.as_bytes()[10] == b'T', "{at}");
}

#[tokio::test(flavor = "multi_thread")]
async fn dates_with_an_offset_and_jetbrains_random_values_are_sent() {
    let server = Server::start();
    let text = format!(
        "GET {}/gen?n={{{{$random.integer(7,8)}}}}&f={{{{$random.float(2,3)}}}}\
         &a={{{{$random.alphabetic(6)}}}}&m={{{{$random.alphanumeric(9)}}}}&x={{{{$random.hexadecimal(5)}}}}\
         &s={{{{$timestamp -1 d}}}}&y={{{{$datetime \"YYYY\" 1 y}}}}&d={{{{$datetime iso8601 2 h}}}}\n\
         X-At: {{{{$localDatetime rfc1123}}}}\n\
         X-Day: {{{{$datetime 'DD-MM-YYYY'}}}}\n",
        server.url("")
    );
    let bundle = read("x.http", text.as_bytes()).unwrap();
    assert_eq!(notes(&bundle), Vec::<String>::new());
    assert_eq!(run(&bundle, &server).await, Vec::<String>::new());
    let sent = &server.requests()[0];
    let target = sent.target();
    let query: std::collections::HashMap<&str, &str> = target
        .split_once('?')
        .unwrap()
        .1
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .collect();
    assert_eq!(query["n"], "7");
    let float: f64 = query["f"].parse().unwrap();
    assert!((2.0..3.0).contains(&float), "{float}");
    assert!(query["a"].len() == 6 && query["a"].chars().all(|c| c.is_ascii_alphabetic()));
    assert!(query["m"].len() == 9 && query["m"].chars().all(|c| c.is_ascii_alphanumeric()));
    assert!(query["x"].len() == 5 && query["x"].chars().all(|c| c.is_ascii_hexdigit()));
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let yesterday: u64 = query["s"].parse().unwrap();
    assert!(now - yesterday - 86_400 < 60, "{yesterday}");
    assert!(query["y"].parse::<u32>().unwrap() >= 2027, "{target}");
    assert!(
        query["d"].contains('T') && query["d"].ends_with('Z'),
        "{target}"
    );
    assert!(sent.header("X-At").unwrap().contains(':'));
    assert_eq!(sent.header("X-Day").unwrap().len(), 10);
}

#[test]
fn a_random_range_outside_a_request_is_left_for_the_user() {
    let bundle = read(
        "x.http",
        b"@n = {{$randomInt 1 3}}\n\nGET http://a.test/{{n}}\n",
    )
    .unwrap();
    assert!(notes(&bundle).join("\n").contains("{{$randomInt 1 3}}"));
}

#[tokio::test(flavor = "multi_thread")]
async fn every_value_of_a_repeated_header_can_still_be_read() {
    let server = Server::start();
    server.reply(
        "/c",
        Reply::new(200)
            .header("X-Thu", "mot")
            .header("x-thu", "hai"),
    );
    let text = format!(
        "GET {}\n\n> {{%\nclient.test(\"hai giá trị\", () => client.assert(\n  \
         response.headers.valuesOf(\"X-THU\").join() === \"mot,hai\"));\n%}}\n",
        server.url("/c")
    );
    let bundle = read("x.http", text.as_bytes()).unwrap();
    assert_eq!(notes(&bundle), Vec::<String>::new());
    assert_eq!(run(&bundle, &server).await, ["+hai giá trị"]);
}

/// Both apps let an unencoded name and password follow `Basic`; sent as is the server rejects them.
#[tokio::test(flavor = "multi_thread")]
async fn a_plainly_written_login_is_sent_encoded_and_kept_out_of_files() {
    let server = Server::start();
    let text = format!(
        "@user = lan\n\nGET {0}/a\nAuthorization: Basic {{{{user}}}} mk-viet-thang-71\n\n###\n\
         GET {0}/b\nauthorization: Basic bGFuOm1r\n",
        server.url("")
    );
    let bundle = read("x.http", text.as_bytes()).unwrap();
    assert!(!written(&bundle).contains("mk-viet-thang-71"));
    assert_eq!(run(&bundle, &server).await, Vec::<String>::new());
    let sent = server.requests();
    let header = |index: usize| sent[index].header("Authorization").map(str::to_owned);
    assert_eq!(
        header(0).as_deref(),
        Some("Basic bGFuOm1rLXZpZXQtdGhhbmctNzE=")
    );
    assert_eq!(header(1).as_deref(), Some("Basic bGFuOm1r"));
}

/// REST Client accepts parameter lines written flush left; read as headers they would be lost.
#[test]
fn query_lines_may_start_at_the_margin() {
    let text = b"GET https://a.test/list\n?page=2\n&size=10\nX-A: 1\n";
    let bundle = read("x.http", text).unwrap();
    let doc = request(&bundle, "https://a.test/list");
    assert_eq!(doc.params.len(), 2);
    assert_eq!(doc.headers.len(), 1);
}

#[test]
fn directives_and_references_without_a_counterpart_are_said() {
    let text = b"import ./chung.http\nrun #dang-nhap\n\n### a\n# @note\n# @no-auto-encoding\n# @url = x\nGET https://a.test/run it\n";
    let bundle = read("x.http", text).unwrap();
    assert_eq!(request(&bundle, "a").settings.encode_url, Some(false));
    let notes = notes(&bundle).join("\n");
    for words in ["`import ./chung.http`", "`run #dang-nhap`", "# @note"] {
        assert!(notes.contains(words), "{words}: {notes}");
    }
    assert!(!notes.contains("@url"), "{notes}");
}

#[test]
fn a_websocket_keeps_its_messages_and_hides_its_secrets() {
    let text = include_bytes!("../../tests/fixtures/http/socket.http");
    let bundle = read("socket.http", text).unwrap();
    let live = socket(&bundle, "live");
    assert_eq!(live.url, "wss://{{host}}/feed");
    assert_eq!(live.params[0].name, "room");
    let token = live.headers[0].value.as_deref().unwrap();
    assert!(token.starts_with("Bearer {{"), "{token}");
    let saved = saved_messages(live);
    assert!(saved[0].starts_with("Message 1 (Json): {"), "{saved:?}");
    assert_eq!(
        saved[1..],
        [
            "Message 2 (Text): ping",
            "Message 3 (Json): {\"type\": \"bye\"}"
        ]
    );
    assert_eq!(live.message.text, live.messages[0].text);
    assert!(
        !written(&bundle).contains("fake-fixture-token"),
        "{}",
        written(&bundle)
    );
    assert_eq!(notes(&bundle).len(), 1, "{:?}", notes(&bundle));
}
