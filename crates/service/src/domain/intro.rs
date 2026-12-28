//! Chỗ để người mới gửi request đầu tiên mà không cần mạng: một server nhỏ chỉ nghe trên máy này,
//! trả lại đúng những gì nó nhận được.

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

/// Kết nối mở ra mà không gửi gì thì bỏ sau chừng này.
const SLOW: Duration = Duration::from_secs(10);

pub(crate) fn routes() -> Vec<Route> {
    vec![Route::new("intro.sample", sample)]
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct SampleParams {
    /// Cổng của lần trước. Còn trống thì dùng lại, để request đã lưu vẫn nối được.
    port: Option<u16>,
}

#[derive(Serialize, TS)]
struct SampleServer {
    /// Ví dụ `http://127.0.0.1:52011`. Thêm `/hello` thì câu trả lời bằng tiếng Anh.
    url: String,
}

/// Server sống tới khi app tắt, nên gọi lại vẫn ra địa chỉ cũ và request đã gửi còn gửi lại được.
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
        // Cổng cũ đã có người dùng thì lấy cổng khác.
        Err(_) if wanted.is_some() => bind(0).await,
        bound => bound,
    }
    .map_err(failed)?;
    let port = listener.local_addr().map_err(failed)?.port();
    tokio::spawn(async move {
        loop {
            match listener.accept().await {
                Ok((stream, _)) => drop(tokio::spawn(talk(stream))),
                // Địa chỉ này được dùng tới khi app tắt, nên hết file descriptor thì đợi rồi nhận tiếp.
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
