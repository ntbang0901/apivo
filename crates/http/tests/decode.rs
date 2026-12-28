//! Decompression as seen by the caller: body, byte counts, observer and decompression bombs.

mod common;

use std::{
    io::Write,
    sync::{Arc, Mutex},
    time::Duration,
};

use common::*;
use flate2::{
    Compression,
    write::{GzEncoder, ZlibEncoder},
};
use s1post_http::{HttpError, Observer, Progress, SendOptions};
use tokio::sync::Notify;

fn gzip(data: &[u8]) -> Vec<u8> {
    let mut encoder = GzEncoder::new(vec![], Compression::best());
    encoder.write_all(data).unwrap();
    encoder.finish().unwrap()
}

fn encoded(encoding: &str, body: &[u8]) -> Vec<u8> {
    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Encoding: {encoding}\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    [head.as_bytes(), body].concat()
}

#[tokio::test]
async fn layers_are_undone_and_both_sizes_are_known() {
    let text = "xin chào ".repeat(1000);
    let zstd = {
        let mut out = Vec::with_capacity(zstd_safe::compress_bound(text.len()));
        zstd_safe::compress(&mut out, text.as_bytes(), 3).unwrap();
        out
    };
    let one = gzip(text.as_bytes());
    let two = gzip(&zstd);
    for (encoding, body) in [("gzip", &one), ("ZSTD, x-gzip", &two)] {
        let server = always(encoded(encoding, body)).await;
        let exchange = send(&client(), get(&server.url("/"))).await;
        let response = exchange.response();
        assert!(response.body == text, "{encoding}");
        assert_eq!(response.body_bytes, body.len() as u64);
        assert_eq!(response.decode_error, None);
        assert_eq!(
            response.headers.get("content-encoding"),
            Some(encoding),
            "the headers are unchanged"
        );
    }
}

#[tokio::test]
async fn lying_about_compression_shows_the_raw_bytes() {
    // Nothing could be decompressed yet.
    let cut = gzip(b"hello hello hello")[..10].to_vec();
    let rar = b"Rar! not a known encoding".to_vec();
    for (encoding, body) in [
        ("gzip", b"{\"plain\":1}".to_vec()),
        ("gzip", cut),
        ("br", b"plain".to_vec()),
        // Read as raw deflate, it turns into garbage all the way without ever failing.
        (
            "deflate",
            "{\"lời\":\"xin chào\",\"list\":[\"lặp lại\"]}".into(),
        ),
        ("rar", rar),
    ] {
        let server = always(encoded(encoding, &body)).await;
        let client = client();
        let exchange = send(&client, get(&server.url("/"))).await;
        assert_eq!(exchange.response().body, body, "{encoding}");
        let reason = exchange.response().decode_error.clone().unwrap();
        assert!(reason.contains(encoding), "{reason}");
        // A broken body does not break the connection.
        send(&client, get(&server.url("/"))).await;
        assert_eq!(server.accepted(), 1);
    }
}

#[tokio::test]
async fn missing_tail_keeps_what_was_unpacked() {
    let text = "xin chào ".repeat(1000);
    let whole = gzip(text.as_bytes());
    let mut zlib = ZlibEncoder::new(vec![], Compression::best());
    zlib.write_all(text.as_bytes()).unwrap();
    let zlib = zlib.finish().unwrap();
    for (encoding, body) in [
        ("gzip", &whole[..whole.len() - 4]),
        ("gzip", &whole[..whole.len() - 8]),
        ("deflate", &zlib[..zlib.len() - 4]),
    ] {
        let server = always(encoded(encoding, body)).await;
        let exchange = send(&client(), get(&server.url("/"))).await;
        let response = exchange.response();
        assert!(response.body == text, "{encoding}");
        assert_eq!(response.decode_error, None);
        let warnings = &exchange.last().warnings;
        assert!(warnings[0].contains(encoding), "{warnings:?}");
    }
}

#[tokio::test]
async fn too_many_layers_are_left_alone() {
    let list = |count| vec!["gzip"; count].join(", ");
    let server = always(encoded(&list(20_000), b"hello")).await;
    let exchange = send(&client(), get(&server.url("/"))).await;
    assert_eq!(exchange.response().body, "hello");
    let reason = exchange.response().decode_error.clone().unwrap();
    assert!(reason.contains("8 layers"), "{reason}");

    let packed = (0..8).fold(b"hello".to_vec(), |data, _| gzip(&data));
    let server = always(encoded(&list(8), &packed)).await;
    let exchange = send(&client(), get(&server.url("/"))).await;
    assert_eq!(exchange.response().body, "hello");
}

#[tokio::test]
async fn bodies_that_must_be_empty_are_not_decoded() {
    let server =
        always("HTTP/1.1 200 OK\r\nContent-Encoding: gzip\r\nContent-Length: 0\r\n\r\n").await;
    let exchange = send(&client(), get(&server.url("/"))).await;
    assert_eq!(exchange.response().decode_error, None);
    let exchange = send(&client(), request("HEAD", &server.url("/"))).await;
    assert_eq!(exchange.response().decode_error, None);
}

#[tokio::test]
async fn compression_bombs_stop_at_the_limit() {
    let bomb = gzip(&vec![0; 50_000_000]);
    assert!(bomb.len() < 60_000);
    let twice = gzip(&bomb);
    for (encoding, body) in [("gzip", &bomb), ("gzip, gzip", &twice)] {
        let server = always(encoded(encoding, body)).await;
        let options = SendOptions {
            max_body: Some(1_000_000),
            ..options()
        };
        let error = send_with(&client(), get(&server.url("/")), &options)
            .await
            .unwrap_err();
        assert!(matches!(
            error.error,
            HttpError::BodyTooLarge { limit: 1_000_000 }
        ));
        let kept = error.hops[0].response.as_ref().unwrap().body.len();
        assert!(kept <= 1_000_000, "{kept}");
    }
}

#[derive(Default)]
struct Watcher {
    text: Mutex<Vec<u8>>,
    seen: Notify,
}

impl Observer for Watcher {
    fn on_progress(&self, progress: Progress) {
        if let Progress::Chunk(data) = progress {
            self.text.lock().unwrap().extend_from_slice(&data);
            self.seen.notify_one();
        }
    }
}

#[tokio::test]
async fn compressed_events_are_seen_as_they_arrive() {
    let next = Arc::new(Notify::new());
    let go = next.clone();
    let server = server(move |mut conn| {
        let go = go.clone();
        async move {
            conn.request().await;
            conn.send("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Encoding: gzip\r\n\r\n").await;
            let mut encoder = GzEncoder::new(vec![], Compression::fast());
            for event in 0..3 {
                encoder.write_all(format!("data: {event}\n\n").as_bytes()).unwrap();
                encoder.flush().unwrap();
                conn.send(std::mem::take(encoder.get_mut())).await;
                go.notified().await;
            }
            conn.send(encoder.finish().unwrap()).await;
        }
    })
    .await;
    let watcher = Arc::new(Watcher::default());
    let options = SendOptions {
        observer: Some(watcher.clone()),
        ..options()
    };
    let (client, request) = (client(), get(&server.url("/")));
    let sending = tokio::spawn(async move { send_with(&client, request, &options).await });
    let mut expected = String::new();
    for event in 0..3 {
        // The server only sends an event after the previous one reached the viewer.
        expected += &format!("data: {event}\n\n");
        while *watcher.text.lock().unwrap() != expected.as_bytes() {
            let seen = tokio::time::timeout(Duration::from_secs(5), watcher.seen.notified());
            seen.await.expect("the event was held back");
        }
        next.notify_one();
    }
    let exchange = sending.await.unwrap().unwrap();
    assert_eq!(exchange.response().body, expected);
}
