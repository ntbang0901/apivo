//! Hỏi server danh sách service và file định nghĩa của chúng.

use s1post_core::{Body, Headers, Request, WireUrl};
use s1post_grpc::{
    frame::{self, Frames},
    reflection::{ReflectError, Reflection, Version},
    status,
};
use s1post_http::{Client, Download, HttpError, SendOptions};

use crate::wire::{self, ConnectError};

/// Câu trả lời reflection lớn hơn thế này là server đang trả lời linh tinh.
const MAX_ANSWER: u64 = 16 << 20;

pub const NO_REFLECTION: &str =
    "server không bật reflection. Chọn file .proto để có danh sách method";

#[derive(Debug, thiserror::Error)]
pub enum ReflectFailure {
    #[error("{NO_REFLECTION}")]
    Off,
    #[error("server đòi đăng nhập mới cho xem danh sách method")]
    Denied,
    #[error("{0}")]
    NotGrpc(String),
    #[error("server từ chối cho xem danh sách method: {name} {message}")]
    Refused { name: &'static str, message: String },
    #[error(transparent)]
    Answer(#[from] ReflectError),
    #[error(transparent)]
    Connect(#[from] ConnectError),
    #[error(transparent)]
    Http(#[from] HttpError),
    #[error("server không trả lời kịp khi được hỏi danh sách method")]
    Slow,
}

/// Các `FileDescriptorProto` của mọi service. Hỏi bản v1 trước, server cũ thì hỏi v1alpha.
pub async fn reflect(
    client: &Client,
    options: &SendOptions,
    address: &WireUrl,
    headers: &Headers,
) -> Result<Vec<Vec<u8>>, ReflectFailure> {
    let asking = async {
        for version in [Version::V1, Version::V1Alpha] {
            let mut url = address.clone();
            url.path = format!("{}/{}", address.path, version.path());
            let request = Request {
                method: "POST".into(),
                url,
                headers: headers.clone(),
                body: Body::empty(),
            };
            match ask(client, request, options).await {
                Err(ReflectFailure::Off) => {}
                other => return other,
            }
        }
        Err(ReflectFailure::Off)
    };
    tokio::time::timeout(wire::CONNECT, asking)
        .await
        .unwrap_or(Err(ReflectFailure::Slow))
}

async fn ask(
    client: &Client,
    request: Request,
    options: &SendOptions,
) -> Result<Vec<Vec<u8>>, ReflectFailure> {
    let tls = request.url.is_tls();
    let mut duplex = wire::open(client, request, options).await?;
    let (mut reflection, first) = Reflection::start();
    duplex.upload.send(frame::encode(&first)).await;
    let head = duplex.download.head().await;
    let (status, headers) = head.map_err(|error| match wire::silent_server(&error, tls) {
        Some(known) => ReflectFailure::NotGrpc(known.to_owned()),
        None => error.into(),
    })?;
    if let Some(reported) = wire::reported(&headers) {
        return Err(refusal(reported.code, reported.message));
    }
    if let Some(problem) = wire::not_grpc(status, &headers) {
        return Err(ReflectFailure::NotGrpc(problem));
    }
    let mut frames = Frames::new(Some(MAX_ANSWER), headers.get("grpc-encoding"));
    while !reflection.is_done() {
        let Some(data) = duplex.download.data().await? else {
            return Err(ending(&mut duplex.download).await);
        };
        frames.push(&data);
        while let Some(answer) = frames.next_message().map_err(|_| ReflectError::Broken)? {
            for question in reflection.receive(&answer)? {
                duplex.upload.send(frame::encode(&question)).await;
            }
        }
    }
    duplex.upload.finish();
    Ok(reflection.into_files())
}

async fn ending(download: &mut Download) -> ReflectFailure {
    match download.trailers().await {
        Err(error) => error.into(),
        Ok(trailers) => match wire::reported(&trailers) {
            Some(reported) if reported.code != status::OK => {
                refusal(reported.code, reported.message)
            }
            _ => ReflectError::Broken.into(),
        },
    }
}

fn refusal(code: u32, message: String) -> ReflectFailure {
    match code {
        status::UNIMPLEMENTED => ReflectFailure::Off,
        status::PERMISSION_DENIED | status::UNAUTHENTICATED => ReflectFailure::Denied,
        other => ReflectFailure::Refused {
            name: status::name(other),
            message,
        },
    }
}
