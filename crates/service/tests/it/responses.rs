use base64::{Engine as _, engine::general_purpose::STANDARD};
use s1post_service::ErrorCode;
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};

use crate::support::{Bench, request};

const BOOKS: &str =
    r#"{"items":[{"id":9007199254740993,"giá":12.50},{"id":2,"giá":8}],"next":"x"}"#;

/// Sends a real request to a server returning this content, then returns its view name.
async fn receive(bench: &Bench, content_type: &str, body: impl Into<Vec<u8>>) -> Value {
    let server = Server::start();
    let reply = Reply::new(200)
        .body(body)
        .header("Content-Type", content_type);
    server.reply("/x", reply);
    let doc = request("a", server.url("/x"));
    let report = bench.send(json!({ "doc": doc })).await;
    json!({ "id": report["id"], "contentType": content_type })
}

fn with(view: &Value, changes: Value) -> Value {
    let mut view = view.clone();
    for (name, value) in changes.as_object().unwrap() {
        view[name] = value.clone();
    }
    view
}

async fn text(bench: &Bench, view: &Value) -> String {
    let info = bench.call("response.view", json!({ "view": view })).await;
    let mut text = String::new();
    for index in 0..info["parts"].as_u64().unwrap() {
        let params = json!({ "view": view, "index": index });
        text += bench.call("response.part", params).await.as_str().unwrap();
    }
    assert_eq!(info["length"], text.encode_utf16().count());
    text
}

#[tokio::test(flavor = "multi_thread")]
async fn a_body_is_read_the_way_the_user_chose() {
    let bench = Bench::new().await;
    let view = receive(&bench, "application/json", "{\"a\":\"Tiếng Việt 🦗\"}").await;
    let info = bench.call("response.view", json!({ "view": view })).await;
    assert_eq!(
        info,
        json!({
            "kind": "json", "detected": "json", "charset": "UTF-8", "charsetSource": "default",
            "pretty": false, "problem": null, "broken": false, "parts": 1, "length": 21,
            "lines": 1, "results": null, "svg": false, "hasPaths": true, "piece": null,
        })
    );
    assert_eq!(text(&bench, &view).await, "{\"a\":\"Tiếng Việt 🦗\"}");
    let laid_out = with(&view, json!({ "indent": "  " }));
    assert_eq!(
        text(&bench, &laid_out).await,
        "{\n  \"a\": \"Tiếng Việt 🦗\"\n}"
    );
    let plain = with(&view, json!({ "indent": "  ", "kind": "text" }));
    let info = bench.call("response.view", json!({ "view": plain })).await;
    assert_eq!(
        (&info["kind"], &info["detected"]),
        (&json!("text"), &json!("json"))
    );
    assert_eq!(info["pretty"], false);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_body_can_be_read_as_base64() {
    let bench = Bench::new().await;
    let body: Vec<u8> = (0..=255).collect();
    let view = receive(&bench, "image/png", body.clone()).await;
    let encoded = with(&view, json!({ "base64": true }));
    let info = bench
        .call("response.view", json!({ "view": encoded }))
        .await;
    assert_eq!(
        (&info["kind"], &info["detected"], &info["lines"]),
        (&json!("text"), &json!("image"), &json!(5))
    );
    let shown = text(&bench, &encoded).await;
    assert!(shown.lines().all(|line| line.len() <= 76));
    assert_eq!(STANDARD.decode(shown.replace('\n', "")).unwrap(), body);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_long_body_comes_in_parts() {
    let bench = Bench::new().await;
    let body = "Dế Mèn 🦗\r\n".repeat(150_000);
    let view = receive(&bench, "text/plain", body.clone()).await;
    let info = bench.call("response.view", json!({ "view": view })).await;
    assert!(info["parts"].as_u64().unwrap() > 1);
    assert_eq!(info["lines"], 150_000);
    assert!(text(&bench, &view).await == body);
    let error = bench
        .fails("response.part", json!({ "view": view, "index": 99 }))
        .await;
    assert_eq!(error.code, ErrorCode::Invalid);
}

#[tokio::test(flavor = "multi_thread")]
async fn letters_follow_the_charset() {
    let bench = Bench::new().await;
    // "Việt" with the dot-below as a combining mark, as Windows still writes it.
    let body = b"<p>Vi\xea\xf2t</p>";
    let view = receive(&bench, "text/html; charset=windows-1258", body).await;
    assert_eq!(text(&bench, &view).await, "<p>Việt</p>");
    let info = bench.call("response.view", json!({ "view": view })).await;
    assert_eq!(info["charset"], "windows-1258");
    assert_eq!(info["charsetSource"], "header");

    let guessed = receive(&bench, "text/html", body).await;
    let info = bench
        .call("response.view", json!({ "view": guessed }))
        .await;
    assert_eq!(info["broken"], true);
    let chosen = with(&guessed, json!({ "charset": "windows-1258" }));
    assert_eq!(text(&bench, &chosen).await, "<p>Việt</p>");

    let page = format!(
        "response/{}/page/windows-1258",
        view["id"].as_str().unwrap()
    );
    let page = bench.app.blob(&page).unwrap();
    assert_eq!(page.mime, "text/html; charset=utf-8");
    assert_eq!(page.bytes, "<p>Việt</p>");

    let unknown = with(&view, json!({ "charset": "tcvn" }));
    let error = bench
        .fails("response.view", json!({ "view": unknown }))
        .await;
    assert_eq!(error.message, "the app does not know the charset tcvn");
}

#[tokio::test(flavor = "multi_thread")]
async fn json_can_be_tried_first() {
    let bench = Bench::new().await;
    let view = receive(&bench, "text/csv", "123").await;
    let kind = async |view: Value| {
        bench.call("response.view", json!({ "view": view })).await["kind"].clone()
    };
    assert_eq!(kind(view.clone()).await, "csv");
    assert_eq!(
        kind(with(&view, json!({ "jsonFirst": true }))).await,
        "json"
    );
    let words = receive(&bench, "text/csv", "tên;giá").await;
    assert_eq!(
        kind(with(&words, json!({ "jsonFirst": true }))).await,
        "csv"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn ways_of_showing_a_response_are_kept() {
    let bench = Bench::new().await;
    let mut settings = bench.call("settings.get", json!({})).await;
    assert_eq!(
        settings["response"],
        json!({ "jsonFirst": false, "keepLinkHeaders": false })
    );
    settings["response"]["jsonFirst"] = json!(true);
    bench
        .call("settings.set", json!({ "settings": settings }))
        .await;
    assert_eq!(
        bench.call("settings.get", json!({})).await["response"]["jsonFirst"],
        true
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_filter_replaces_the_body() {
    let bench = Bench::new().await;
    let view = receive(&bench, "application/json", BOOKS).await;
    let filtered = |language: &str, text: &str| {
        let filter = json!({ "language": language, "text": text });
        with(&view, json!({ "filter": filter, "indent": "  " }))
    };
    let path = filtered("jsonpath", "$.items[*].id");
    let info = bench.call("response.view", json!({ "view": path })).await;
    assert_eq!(info["results"], 2);
    assert_eq!(text(&bench, &path).await, "[\n  9007199254740993,\n  2\n]");
    let program = filtered("jq", ".items[] | {id}");
    assert_eq!(
        text(&bench, &program).await,
        "{\n  \"id\": 9007199254740993\n}\n{\n  \"id\": 2\n}"
    );
    let wrong = filtered("jsonpath", "$.items[");
    let error = bench.fails("response.view", json!({ "view": wrong })).await;
    assert_eq!(error.code, ErrorCode::Refused);
    assert_eq!(error.detail, Some(json!({ "at": 8 })));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_value_knows_where_it_came_from() {
    let bench = Bench::new().await;
    let view = receive(&bench, "application/json", BOOKS).await;
    let at = async |view: &Value, line: u32, column: u32| {
        let params = json!({ "view": view, "line": line, "column": column });
        let place = bench.call("response.at", params.clone()).await;
        (
            place["path"].clone(),
            bench.call("response.value", params).await,
        )
    };
    let pretty = with(&view, json!({ "indent": "  " }));
    // Line 5 is `"giá": 12.50` of the first element.
    assert_eq!(
        at(&pretty, 5, 14).await,
        (json!(["items", 0, "giá"]), json!("12.50"))
    );
    assert_eq!(
        at(&pretty, 7, 4).await,
        (
            json!(["items", 1]),
            json!("{\n  \"id\": 2,\n  \"giá\": 8\n}")
        )
    );
    // Clicking the blank after the comma at line end: a number, then an object's closing brace.
    assert_eq!(at(&pretty, 4, 99).await.0, json!(["items", 0, "id"]));
    assert_eq!(at(&pretty, 6, 6).await.0, json!(["items", 0]));
    assert_eq!(at(&pretty, 2, 99).await.0, json!(["items"]));
    let filtered = |language: &str, text: &str| {
        with(
            &view,
            json!({ "filter": { "language": language, "text": text } }),
        )
    };
    let prices = filtered("jsonpath", "$.items[?@.id == 2]");
    assert_eq!(text(&bench, &prices).await, r#"[{"id":2,"giá":8}]"#);
    assert_eq!(
        at(&prices, 1, 9).await,
        (json!(["items", 1, "giá"]), json!("8"))
    );
    assert_eq!(at(&prices, 1, 0).await.0, Value::Null);
    let one = filtered("jsonpath", "$.items[1]");
    assert_eq!(at(&one, 1, 9).await.0, json!(["items", 1, "giá"]));
    let made = filtered("jq", ".items | length");
    assert_eq!(at(&made, 1, 0).await, (Value::Null, json!("2")));
    let outside = json!({ "view": view, "line": 9, "column": 0 });
    assert_eq!(bench.call("response.at", outside).await, Value::Null);
}

#[tokio::test(flavor = "multi_thread")]
async fn values_in_a_row_have_no_path() {
    let bench = Bench::new().await;
    let view = receive(&bench, "application/x-ndjson", "{\"a\":1}\n{\"a\":22}\n").await;
    let info = bench.call("response.view", json!({ "view": view })).await;
    assert_eq!(
        (&info["kind"], &info["hasPaths"]),
        (&json!("json"), &json!(false))
    );
    let place = json!({ "view": view, "line": 2, "column": 6 });
    let found = bench.call("response.at", place.clone()).await;
    assert_eq!(found, json!({ "path": null }));
    assert_eq!(bench.call("response.value", place).await, "22");
    let filter = json!({ "language": "jq", "text": ".a" });
    let filtered = with(&view, json!({ "filter": filter }));
    assert_eq!(text(&bench, &filtered).await, "1\n22");
}

#[tokio::test(flavor = "multi_thread")]
async fn suggestions_come_from_real_keys() {
    let bench = Bench::new().await;
    let view = receive(&bench, "application/json", BOOKS).await;
    let shape = bench.call("response.shape", json!({ "view": view })).await;
    assert_eq!(
        shape,
        json!({ "": ["items", "next"], "/items/*": ["id", "giá"] })
    );
    let text = receive(&bench, "text/plain", "không phải JSON").await;
    let shape = bench.call("response.shape", json!({ "view": text })).await;
    assert_eq!(shape, json!({}));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_table_is_sorted_and_searched() {
    let bench = Bench::new().await;
    let csv = "tên;giá\r\nSố đỏ;12\r\n\"Dế; Mèn\";8\r\nTắt đèn;100\r\n";
    let view = receive(&bench, "text/csv", csv).await;
    let params = json!({ "view": view, "sort": 1, "descending": true, "from": 0, "count": 2 });
    let page = bench.call("response.table", params).await;
    assert_eq!(page["columns"], json!(["tên", "giá"]));
    assert_eq!((&page["rows"], &page["found"]), (&json!(3), &json!(3)));
    assert_eq!(page["page"][0]["index"], 2);
    assert_eq!(page["page"][1]["cells"][0]["text"], "Số đỏ");
    let params = json!({ "view": view, "filter": "MÈN", "from": 0, "count": 9 });
    let page = bench.call("response.table", params).await;
    assert_eq!((&page["rows"], &page["found"]), (&json!(3), &json!(1)));
    let row = bench
        .call("response.row", json!({ "view": view, "index": 1 }))
        .await;
    assert_eq!(row, json!(["Dế; Mèn", "8"]));

    let text = receive(&bench, "application/json", "[1,2]").await;
    let params = json!({ "view": text, "from": 0, "count": 9 });
    assert_eq!(bench.call("response.table", params).await, Value::Null);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_finished_stream_is_a_list_of_events() {
    let bench = Bench::new().await;
    let long = "ă".repeat(3000);
    let stream = format!("event: giá\nid: 7\ndata: {{\"a\":1}}\n\ndata: {long}\n\ndata: dở");
    let view = receive(&bench, "text/event-stream", stream).await;
    let params = json!({ "view": view, "from": 0, "count": 9 });
    let page = bench.call("response.events", params).await;
    assert_eq!(
        page["kinds"],
        json!([{ "name": "giá", "count": 1 }, { "name": "message", "count": 2 }])
    );
    let mut first = page["page"][0].clone();
    let at = first.as_object_mut().unwrap().remove("at").unwrap();
    assert!(at.is_number(), "{at}");
    assert_eq!(
        first,
        json!({
            "index": 0, "kind": "giá", "id": "7", "data": "{\"a\":1}", "cut": false,
            "retry": null, "unfinished": false,
        })
    );
    assert_eq!(page["page"][1]["cut"], true);
    assert_eq!(page["page"][2]["unfinished"], true);
    let whole = bench
        .call("response.event", json!({ "view": view, "index": 1 }))
        .await;
    assert_eq!(whole, long);
    let params = json!({ "view": view, "kind": "message", "filter": "DỞ", "from": 0, "count": 9 });
    let page = bench.call("response.events", params).await;
    assert_eq!((&page["total"], &page["found"]), (&json!(3), &json!(1)));
}

#[tokio::test(flavor = "multi_thread")]
async fn bytes_come_as_needed() {
    let bench = Bench::new().await;
    let view = receive(
        &bench,
        "application/octet-stream",
        b"\x89PNG\r\n\x1a\n\0\xff",
    )
    .await;
    let info = bench.call("response.view", json!({ "view": view })).await;
    assert_eq!(
        (&info["kind"], &info["parts"]),
        (&json!("image"), &json!(0))
    );
    let params = json!({ "id": view["id"], "from": 8, "count": 99 });
    assert_eq!(bench.call("response.bytes", params).await, "00ff");
    let blob = format!("response/{}", view["id"].as_str().unwrap());
    assert_eq!(bench.app.blob(&blob).unwrap().mime, "image/png");
}

#[tokio::test(flavor = "multi_thread")]
async fn messagepack_is_read_as_json() {
    let bench = Bench::new().await;
    let view = receive(&bench, "application/msgpack", b"\x81\xa1a\x93\x01\x02\x03").await;
    assert_eq!(text(&bench, &view).await, r#"{"a":[1,2,3]}"#);
    let filter = json!({ "language": "jq", "text": ".a[2]" });
    assert_eq!(
        text(&bench, &with(&view, json!({ "filter": filter }))).await,
        "3"
    );
    let broken = receive(&bench, "application/msgpack", b"\x93\x01").await;
    let info = bench.call("response.view", json!({ "view": broken })).await;
    assert_eq!(info["parts"], 0);
    assert!(
        info["problem"]["message"]
            .as_str()
            .unwrap()
            .contains("cut off")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_response_is_saved_in_every_form() {
    let bench = Bench::new().await;
    let view = receive(&bench, "application/json", BOOKS).await;
    let path = bench.root().join("lưu.json");
    let save = async |extra: Value| {
        let params = with(&json!({ "id": view["id"], "path": path }), extra);
        bench.call("response.save", params).await;
        std::fs::read_to_string(&path).unwrap()
    };
    assert_eq!(save(json!({})).await, BOOKS);
    let filter = json!({ "language": "jsonpath", "text": "$.next" });
    let next = with(&view, json!({ "filter": filter }));
    assert_eq!(save(json!({ "view": next })).await, "\"x\"");
    assert_eq!(save(json!({ "text": "đẹp" })).await, "đẹp");
    let head = "HTTP/1.1 200 OK\r\n\r\n";
    assert_eq!(
        save(json!({ "head": head })).await,
        format!("{head}{BOOKS}")
    );

    let nowhere = json!({ "id": view["id"], "path": bench.root().join("không có/a.json") });
    let error = bench.fails("response.save", nowhere).await;
    assert!(error.message.starts_with("could not write "));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_forgotten_response_says_so() {
    let bench = Bench::new().await;
    let view = json!({ "id": "đã quên", "contentType": "" });
    let error = bench.fails("response.view", json!({ "view": view })).await;
    assert_eq!(error.code, ErrorCode::NotFound);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_piece_of_a_film_says_that_it_is_one() {
    let bench = Bench::new().await;
    let opening = b"\0\0\0\x0cftypmp41\0\0\0\x08moov";
    let whole = [&opening[..], b"\0\0\0\x0cmdat...."].concat();
    let mut pieces = vec![];
    for body in [opening.to_vec(), whole] {
        let view = receive(&bench, "video/mp4", body).await;
        let info = bench.call("response.view", json!({ "view": view })).await;
        assert_eq!(info["kind"], "video");
        pieces.push(info["piece"].clone());
    }
    assert_eq!(pieces, [json!("opening"), Value::Null]);
}
