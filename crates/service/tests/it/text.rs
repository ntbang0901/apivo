use s1post_service::ErrorCode;
use s1post_testkit::{Reply, Server};
use serde_json::json;

use crate::support::{Bench, request};

#[tokio::test(flavor = "multi_thread")]
async fn text_is_laid_out_for_reading() {
    let bench = Bench::new().await;
    let params = json!({ "text": "{\"a\":[1,{{b}}]}", "kind": "json", "indent": "\t" });
    assert_eq!(
        bench.call("text.format", params).await,
        "{\n\t\"a\": [\n\t\t1,\n\t\t{{b}}\n\t]\n}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn text_that_cannot_be_laid_out_says_where() {
    let bench = Bench::new().await;
    let params = json!({ "text": "{\n  \"a\" 1\n}", "kind": "json", "indent": "  " });
    let error = bench.fails("text.format", params).await;
    assert_eq!(error.code, ErrorCode::Refused);
    assert_eq!(error.message, "dòng 2, cột 7: thiếu dấu hai chấm");
    assert_eq!(error.detail, Some(json!({ "line": 2, "column": 7 })));

    let params = json!({ "text": "x", "kind": "image", "indent": "  " });
    let error = bench.fails("text.format", params).await;
    assert_eq!(error.code, ErrorCode::Refused);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_being_typed_says_how_many_bytes_it_will_be() {
    let bench = Bench::new().await;
    let params = json!({ "kind": "hex", "text": "0x68 0x69" });
    assert_eq!(bench.call("text.encode", params).await, 2);
    let params = json!({ "kind": "base64", "text": "aGk\n!" });
    let error = bench.fails("text.encode", params).await;
    assert!(error.message.starts_with("dòng 2:"), "{}", error.message);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_response_can_be_read_laid_out() {
    let server = Server::start();
    let json = |body: &str| {
        Reply::from_json(
            &json!({ "headers": [["Content-Type", "application/json"]], "body": body }),
        )
    };
    server.reply("/good", json("{\"a\":1}"));
    server.reply("/broken", json("{\"a\":1"));
    let bench = Bench::new().await;
    let read = async |path: &str| {
        let doc = request("a", server.url(path));
        let id = bench.send(json!({ "doc": doc })).await["id"].clone();
        let params = json!({ "id": id, "indent": "  " });
        bench.call("response.text", params).await
    };
    assert_eq!(
        read("/good").await,
        json!({ "text": "{\n  \"a\": 1\n}", "kind": "json", "pretty": true })
    );
    assert_eq!(
        read("/broken").await,
        json!({ "text": "{\"a\":1", "kind": "json", "pretty": false })
    );
}
