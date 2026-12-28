//! Asks the server for its service list and definition files.

use s1post_core::{Body, Headers, Request, WireUrl};
use s1post_grpc::{
    frame::{self, Frames},
    reflection::{ReflectError, Reflection, Version},
    status,
};
use s1post_http::{Client, Download, HttpError, SendOptions};

use crate::wire::{self, ConnectError};

/// A reflection answer larger than this means the server is answering nonsense.
const MAX_ANSWER: u64 = 16 << 20;

pub const NO_REFLECTION: &str =
    "the server does not have reflection turned on. Choose a .proto file to get the method list";

#[derive(Debug, thiserror::Error)]
pub enum ReflectFailure {
    #[error("{NO_REFLECTION}")]
    Off,
    #[error("the server requires authentication to list the methods")]
    Denied,
    #[error("{0}")]
    NotGrpc(String),
    #[error("the server refused to list the methods: {name} {message}")]
    Refused { name: &'static str, message: String },
    #[error(transparent)]
    Answer(#[from] ReflectError),
    #[error(transparent)]
    Connect(#[from] ConnectError),
    #[error(transparent)]
    Http(#[from] HttpError),
    #[error("the server did not answer in time when asked for the method list")]
    Slow,
}

/// The `FileDescriptorProto`s of every service. Asks v1 first, then v1alpha for old servers.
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
