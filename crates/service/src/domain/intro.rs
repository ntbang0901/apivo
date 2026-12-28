//! A place for newcomers to send their first request without a network: a small server listening
//! only on this machine that echoes what it receives.

use std::{net::Ipv4Addr, time::Duration};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use tokio::{
    io::AsyncWriteExt,
    net::{TcpListener, TcpStream},
    time::{sleep, timeout},
};
use ts_rs::TS;

use super::login::listen::{self, Request};
use crate::{ApiError, ctx::Ctx, route::Route};

/// A connection that sends nothing is dropped after this long.
const SLOW: Duration = Duration::from_secs(10);

pub(crate) fn routes() -> Vec<Route> {
    vec![Route::new("intro.sample", sample)]
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct SampleParams {
    /// The previous port. Reused when free, so saved requests still connect.
    port: Option<u16>,
}

#[derive(Serialize, TS)]
struct SampleServer {
    /// For example `http://127.0.0.1:52011`. `/hello` answers in English.
    url: String,
}

/// The server lives until the app quits, so calling again returns the same address.
async fn sample(ctx: Ctx, params: SampleParams) -> Result<SampleServer, ApiError> {
    let port = ctx
        .app
        .sample()
        .get_or_try_init(|| open(params.port))
        .await?;
    Ok(SampleServer {
        url: format!("http://127.0.0.1:{port}"),
    })
}

async fn open(wanted: Option<u16>) -> Result<u16, ApiError> {
    let failed =
        |error| ApiError::refused(format!("could not open a port on this machine: {error}"));
    let bind = |port| TcpListener::bind((Ipv4Addr::LOCALHOST, port));
    let listener = match bind(wanted.unwrap_or(0)).await {
        // If the old port is taken, use another.
        Err(_) if wanted.is_some() => bind(0).await,
        bound => bound,
    }
    .map_err(failed)?;
    let port = listener.local_addr().map_err(failed)?.port();
    tokio::spawn(async move {
        loop {
            match listener.accept().await {
                Ok((stream, _)) => drop(tokio::spawn(talk(stream))),
                // This address is used until the app quits, so on running out of file descriptors
                // wait and accept again.
                Err(_) => sleep(Duration::from_millis(50)).await,
            }
        }
    });
    Ok(port)
}

async fn talk(mut stream: TcpStream) {
    let Ok(Some(request)) = timeout(SLOW, listen::read(&mut stream)).await else {
        return;
    };
    let body = format!("{:#}\n", answer(&request));
    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes()).await;
    if request.method != "HEAD" {
        let _ = stream.write_all(body.as_bytes()).await;
    }
    let _ = stream.shutdown().await;
}

fn answer(request: &Request) -> Value {
    let (path, query) = request
        .target
        .split_once('?')
        .unwrap_or((&request.target, ""));
    let english = path.starts_with("/hello");
    let pick = |vietnamese: &'static str, other: &'static str| {
        if english { other } else { vietnamese }
    };
    let mut received = Map::new();
    received.insert("method".into(), request.method.clone().into());
    for (name, value) in [
        (pick("duongDan", "path"), path),
        (pick("thamSo", "query"), query),
        ("body", &request.body),
    ] {
        if !value.is_empty() {
            received.insert(name.into(), value.into());
        }
    }
    json!({
        pick("loiChao", "message"): pick(
            "Chào bạn! Đây là response đầu tiên của bạn.",
            "Hello! This is your first response.",
        ),
        pick("nhanDuoc", "received"): received,
        pick("thuTiep", "next"): pick(
            "Thêm ?ten=ban vào địa chỉ rồi gửi lại để thấy server nhận được gì.",
            "Add ?name=you to the address and send again to see what the server receives.",
        ),
    })
}
