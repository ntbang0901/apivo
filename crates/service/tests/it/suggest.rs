use std::time::{Duration, Instant};

use s1post_local::{Db, NewHistory, now};
use s1post_service::ErrorCode;
use s1post_testkit::Server;
use serde_json::{Value, json};

use crate::support::{Bench, request};

const HOUR: i64 = 60 * 60 * 1000;

/// Ghi thẳng vào lịch sử, như những lần gửi từ trước.
fn remember(bench: &Bench, list: &[(&str, &str, i64)]) {
    let db = Db::open(&bench.data_dir().join("s1post.db")).unwrap();
    for (method, url, hours_ago) in list {
        let new = NewHistory {
            at: now() - hours_ago * HOUR,
            method: (*method).into(),
            url: (*url).into(),
            source: "send".into(),
            request: json!({ "method": method, "url": url }),
            ..NewHistory::default()
        };
        db.add_history(&bench.workspace, &new).unwrap();
    }
}

async fn suggest(bench: &Bench, text: &str) -> Vec<String> {
    let params = json!({ "text": text, "limit": 8 });
    let list = bench.call("suggest.urls", params).await;
    let brief = |one: &Value| {
        let source = match one["source"]["type"].as_str() {
            Some("item") => {
                let path = one["source"]["path"].as_array().unwrap().iter();
                path.map(|name| name.as_str().unwrap())
                    .collect::<Vec<_>>()
                    .join("/")
            }
            _ => "lịch sử".into(),
        };
        format!(
            "{} {} ({source})",
            one["method"].as_str().unwrap(),
            one["url"].as_str().unwrap()
        )
    };
    list.as_array().unwrap().iter().map(brief).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn the_start_of_the_host_wins_then_recent_then_often() {
    let bench = Bench::new().await;
    remember(
        &bench,
        &[
            ("GET", "https://khac.vn/shop/1", 1),
            ("GET", "https://shop.vn/cu", 24 * 60),
            ("GET", "https://shop.vn/it", 2),
            ("GET", "http://shop.vn/nhieu", 3),
            ("GET", "http://shop.vn/nhieu", 4),
            ("POST", "http://shop.vn/nhieu", 5),
            ("GET", "https://xa.vn", 1),
        ],
    );
    let expected = [
        "GET http://shop.vn/nhieu (lịch sử)",
        "GET https://shop.vn/it (lịch sử)",
        "POST http://shop.vn/nhieu (lịch sử)",
        "GET https://shop.vn/cu (lịch sử)",
        "GET https://khac.vn/shop/1 (lịch sử)",
    ];
    assert_eq!(suggest(&bench, "SHOP").await, expected);
    assert_eq!(suggest(&bench, " https://shop").await, expected);
    let few = json!({ "text": "shop", "limit": 2 });
    let few = bench.call("suggest.urls", few).await;
    assert_eq!(few.as_array().unwrap().len(), 2);
    assert_eq!(suggest(&bench, "https://").await, Vec::<String>::new());
    assert_eq!(suggest(&bench, "không có").await, Vec::<String>::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn saved_requests_are_offered_with_their_place_and_values() {
    let server = Server::start();
    let bench = Bench::new().await;
    let shop = json!({
        "kind": "collection", "name": "API cửa hàng",
        "auth": { "type": "bearer", "token": "{{token}}" },
        "variables": [{ "name": "host", "value": server.url("") }],
    });
    let shop = bench.add(None, shop).await;
    let folder = json!({ "kind": "folder", "name": "Sách" });
    let folder = bench.add(Some(&shop), folder).await;
    let mut doc = request("Danh sách", "{{host}}/books");
    doc["params"] = json!([
        { "name": "page", "value": "1" },
        { "name": "cu", "value": "x", "enabled": false },
        { "name": "api_key", "value": "khoa-that-1" },
    ]);
    doc["body"] = json!({ "type": "json", "text": "{\"a\": 1}" });
    let id = bench.add(Some(&folder), doc.clone()).await;
    let saved = "GET {{host}}/books?page=1&api_key=**** (API cửa hàng/Sách/Danh sách)";
    assert_eq!(suggest(&bench, "/BOOKS").await, [saved]);

    // Vừa gửi chính request đó thì vẫn chỉ có một dòng; gửi bản đã sửa thì có thêm dòng mới.
    bench.send(json!({ "doc": doc, "item": id })).await;
    assert_eq!(suggest(&bench, "books").await, [saved]);
    doc["params"][0]["value"] = json!("2");
    bench.send(json!({ "doc": doc, "item": id })).await;
    let edited = format!("GET {}?page=2&api_key=**** (lịch sử)", server.url("/books"));
    let mut found = suggest(&bench, "books").await;
    found.sort();
    assert_eq!(found, [edited, saved.to_owned()]);
    // Giá trị bị che không được dùng để tìm.
    assert_eq!(suggest(&bench, "khoa-that").await, Vec::<String>::new());

    let params = json!({ "text": "books", "limit": 8, "except": id });
    assert_eq!(bench.call("suggest.urls", params).await, json!([]));

    let host = server.host();
    let params = json!({ "text": host, "limit": 8 });
    let list = bench.call("suggest.urls", params).await;
    let source = &list[0]["source"];
    assert_eq!(source["type"], "history");
    let taken = bench
        .call("suggest.request", json!({ "source": source }))
        .await;
    assert_eq!(taken["parent"], json!(folder));
    assert_eq!(taken["doc"]["url"], "{{host}}/books");
    assert_eq!(taken["doc"]["params"][2]["value"], "khoa-that-1");
    assert_eq!(taken["doc"]["body"]["text"], "{\"a\": 1}");

    let source = json!({ "type": "item", "id": id, "path": [] });
    let taken = bench
        .call("suggest.request", json!({ "source": source }))
        .await;
    assert_eq!(taken["doc"]["params"][0]["value"], "1");
    assert_eq!(taken["parent"], json!(folder));
}

#[tokio::test(flavor = "multi_thread")]
async fn encoded_addresses_are_found_and_shown_as_the_user_types_them() {
    let bench = Bench::new().await;
    let list = [
        ("GET", "https://a.vn/s%C3%A1ch?q=D%E1%BA%BF%20m%C3%A8n", 1),
        ("GET", "https://b.vn/gi%E1%BA%A3m/50%25", 2),
    ];
    remember(&bench, &list);
    let found = ["GET https://a.vn/sách?q=Dế mèn (lịch sử)"];
    for text in [
        "sách",
        "S%C3%A1ch",
        "dế mèn",
        "a.vn/sách?q=Dế",
        "SACH?q=de m",
    ] {
        assert_eq!(suggest(&bench, text).await, found, "{text}");
    }
    let found = ["GET https://b.vn/giảm/50%25 (lịch sử)"];
    assert_eq!(suggest(&bench, "giảm/50%").await, found);
}

#[tokio::test(flavor = "multi_thread")]
async fn passwords_written_in_an_address_are_hidden() {
    let bench = Bench::new().await;
    remember(&bench, &[("GET", "https://an:matkhau9@a.vn/kin", 1)]);
    let shop = json!({ "kind": "collection", "name": "Kho" });
    let shop = bench.add(None, shop).await;
    let doc = request("Kín", "https://an:matkhau9@b.vn/kin");
    bench.add(Some(&shop), doc).await;
    let mut found = suggest(&bench, "/kin").await;
    found.sort();
    let expected = [
        "GET https://****@a.vn/kin (lịch sử)",
        "GET https://****@b.vn/kin (Kho/Kín)",
    ];
    assert_eq!(found, expected);
    assert_eq!(suggest(&bench, "matkhau").await, Vec::<String>::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_suggestion_can_vanish_before_it_is_taken() {
    let bench = Bench::new().await;
    for source in [
        json!({ "type": "history", "id": 9, "at": 0 }),
        json!({ "type": "item", "id": "khong-co", "path": [] }),
    ] {
        let error = bench
            .fails("suggest.request", json!({ "source": source }))
            .await;
        assert_eq!(error.code, ErrorCode::NotFound);
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "đo tốc độ, chạy khi đổi cách tìm"]
async fn a_long_history_is_searched_between_two_keystrokes() {
    let bench = Bench::new().await;
    let db = Db::open(&bench.data_dir().join("s1post.db")).unwrap();
    let report = json!({ "ghi chép": "x".repeat(6000) });
    for number in 0..50_000 {
        let new = NewHistory {
            at: number,
            method: "GET".into(),
            url: format!("https://api{}.shop.vn/orders/{number}?page=1", number % 40),
            source: "send".into(),
            report: report.clone(),
            ..NewHistory::default()
        };
        db.add_history(&bench.workspace, &new).unwrap();
    }
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Lớn" }))
        .await;
    for number in 0..2_000 {
        let doc = request("Đơn", format!("{{{{host}}}}/orders/{number}"));
        bench.add(Some(&shop), doc).await;
    }
    for text in ["or", "orders/123", "không có"] {
        suggest(&bench, text).await;
        let start = Instant::now();
        suggest(&bench, text).await;
        let took = start.elapsed();
        println!("{text}: {took:?}");
        assert!(took < Duration::from_millis(500));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_websocket_is_offered_the_addresses_of_other_websockets() {
    let bench = Bench::new().await;
    remember(&bench, &[("GET", "https://shop.vn/gia", 1)]);
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Chợ" }))
        .await;
    let socket = json!({
        "kind": "websocket", "name": "Giá", "url": "wss://shop.vn/gia",
        "params": [{ "name": "loại", "value": "sách" }],
        "headers": [{ "name": "X-Nguồn", "value": "thử" }],
    });
    let id = bench.add(Some(&shop), socket).await;
    bench
        .add(Some(&shop), request("Sách", "https://shop.vn/sach"))
        .await;

    let http = [
        "GET https://shop.vn/gia (lịch sử)",
        "GET https://shop.vn/sach (Chợ/Sách)",
    ];
    let mut found = suggest(&bench, "shop").await;
    found.sort();
    assert_eq!(found, http);

    let params = json!({ "text": "wss://shop", "limit": 8, "kind": "websocket" });
    let list = bench.call("suggest.urls", params).await;
    assert_eq!(list.as_array().unwrap().len(), 1, "{list}");
    assert_eq!(list[0]["url"], "wss://shop.vn/gia?loại=sách");
    assert_eq!(list[0]["method"], "");
    assert_eq!(list[0]["source"]["id"], json!(id));

    let taken = json!({ "source": list[0]["source"] });
    let taken = bench.call("suggest.request", taken).await;
    assert_eq!(taken["doc"]["url"], "wss://shop.vn/gia");
    assert_eq!(taken["doc"]["headers"][0]["value"], "thử");
    assert_eq!(taken["parent"], json!(shop));
}
