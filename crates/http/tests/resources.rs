//! Open connections and memory must not grow with the number of requests, servers or file size.
//!
//! Everything here is measured on the whole process, so the measurements must run one at a time.

mod common;

use std::time::{Duration, Instant};

use common::*;
use s1post_http::{ConnectionUse, SendOptions, VersionChoice};
use tokio::sync::{Mutex, mpsc};

static ALONE: Mutex<()> = Mutex::const_new(());

/// Files and sockets this process has open.
fn open_files() -> usize {
    std::fs::read_dir("/dev/fd").unwrap().count()
}

/// The server closes its end a little later than the client.
async fn settles_below(limit: usize) -> usize {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let open = open_files();
        if open <= limit || Instant::now() > deadline {
            return open;
        }
        tokio::task::yield_now().await;
    }
}

#[tokio::test]
async fn open_connections_stay_few() {
    let _alone = ALONE.lock().await;
    let server = always(OK).await;
    let client = client();
    let before = open_files();
    for _ in 0..1000 {
        send(&client, get(&server.url("/"))).await;
    }
    assert_eq!(server.accepted(), 1);
    assert!(settles_below(before + 2).await <= before + 2);

    // Each connection costs two sockets because the server is in the same process.
    let limit = before + 2 * 64 + 10;
    for number in 0..200 {
        let pinned = SendOptions {
            connection: ConnectionUse::Pinned(number),
            ..options()
        };
        send_with(&client, get(&server.url("/")), &pinned)
            .await
            .unwrap();
    }
    let open = settles_below(limit).await;
    assert!(
        open <= limit,
        "{open} after 200 pin numbers, {before} at the start"
    );

    let limit = open + 2 * 64 + 10;
    for n in 0..200 {
        let url = format!("http://h{n}.localhost:{}/", server.addr.port());
        send(&client, get(&url)).await;
    }
    let open = settles_below(limit).await;
    assert!(
        open <= limit,
        "{open} after 200 servers, {before} at the start"
    );
}

fn memory_mb() -> u64 {
    let pid = std::process::id().to_string();
    let output = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &pid])
        .output()
        .unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    text.trim().parse::<u64>().unwrap() / 1024
}

/// Discards data as it is read, measuring memory every 20 MB.
struct Meter {
    since: usize,
    tell: mpsc::UnboundedSender<u64>,
}

impl Meter {
    fn got(&mut self, bytes: usize) {
        self.since += bytes;
        if self.since >= 20 << 20 {
            self.since = 0;
            self.tell.send(memory_mb()).unwrap();
        }
    }
}

#[tokio::test]
async fn large_file_is_not_loaded_into_memory() {
    const LEN: usize = 200 << 20;
    let _alone = ALONE.lock().await;
    let path = temp_path("large");
    let file = std::fs::File::create(&path).unwrap();
    file.set_len(LEN as u64).unwrap();

    for version in [VersionChoice::Http1, VersionChoice::Http2Direct] {
        let (tell, mut told) = mpsc::unbounded_channel();
        let server = server(move |mut conn| {
            let mut meter = Meter {
                since: 0,
                tell: tell.clone(),
            };
            async move {
                if version == VersionChoice::Http1 {
                    conn.head().await;
                    let mut left = LEN - conn.buf.len();
                    while left > 0 {
                        conn.buf.clear();
                        if !conn.more().await {
                            return;
                        }
                        left -= conn.buf.len();
                        meter.got(conn.buf.len());
                    }
                    return conn.send(OK).await;
                }
                let mut connection = h2::server::handshake(conn.io).await.unwrap();
                let (request, mut respond) = connection.accept().await.unwrap().unwrap();
                let answering = tokio::spawn(async move {
                    let mut body = request.into_body();
                    while let Some(data) = body.data().await {
                        let len = data.unwrap().len();
                        body.flow_control().release_capacity(len).unwrap();
                        meter.got(len);
                    }
                    let empty: h2::SendStream<bytes::Bytes> = respond
                        .send_response(http::Response::new(()), true)
                        .unwrap();
                    drop(empty);
                });
                while connection.accept().await.is_some() {}
                answering.await.unwrap();
            }
        })
        .await;
        let mut request = request("POST", &server.url("/"));
        request.body.push_file(&path).unwrap();
        let options = SendOptions {
            version,
            ..options()
        };
        let before = memory_mb();
        let exchange = send_with(&client(), request, &options).await.unwrap();
        assert_eq!(exchange.last().request.body_bytes, LEN as u64);
        let mut peak = 0;
        let mut samples = 0;
        while let Ok(now) = told.try_recv() {
            (peak, samples) = (peak.max(now), samples + 1);
        }
        assert!(samples >= 9, "{samples}");
        assert!(
            peak < before + 40,
            "{version:?}: {before} MB then {peak} MB"
        );
        println!("{version:?}: {before} MB, peak {peak} MB");
    }
    std::fs::remove_file(path).unwrap();
}
