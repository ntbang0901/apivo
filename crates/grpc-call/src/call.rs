//! One call from start to end.

use std::{
    convert::Infallible,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use s1post_core::{Body, Headers, Request, WireUrl};
use s1post_grpc::{MethodKind, Schema, status};
use s1post_http::{Duplex, HttpError, SendOptions};
use s1post_runner::call::{Answer, Call, CallError, Signal, Viewer};
use s1post_store::{GrpcDoc, GrpcOptions};

use crate::{
    Schemas, address, answer, head,
    pump::{Refusal, Talk},
    record::End,
    reflect::{ReflectFailure, reflect},
    view::ClosedBy,
    wire::{self, ConnectError},
};

/// The start of the error message, followed by the method name.
pub const NO_METHOD: &str = "the definitions have no method";
const DEFAULT_MAX_MB: u32 = 64;

pub async fn run(schemas: &dyn Schemas, call: Call) -> Result<Answer, CallError> {
    let doc: GrpcDoc = serde_json::from_value(call.doc.clone())
        .map_err(|error| CallError::NotSent(format!("could not read the gRPC request: {error}")))?;
    if doc.method.trim().is_empty() {
        return Err(CallError::NotSent("no method selected".into()));
    }
    let address = address::read(&call.url).map_err(CallError::NotSent)?;
    call.gate.check(&address.url).map_err(HttpError::Barred)?;
    let deadline = doc.options.deadline_ms.filter(|millis| *millis > 0);
    let deadline = deadline.map(|millis| Duration::from_millis(millis.into()));
    let head = head::build(&call.headers, call.auth.as_ref(), &address.url, deadline)
        .map_err(CallError::NotSent)?;
    let options = options(&call.options, &doc.options);

    let schema = schema(schemas, &call, &options, &address.url, &head.headers).await?;
    let Some(method) = schema.method(&doc.method) else {
        let broken = schema.unusable().first();
        let why = broken.map_or_else(String::new, |problem| format!("; {}", problem.text));
        return Err(CallError::NotSent(format!(
            "{NO_METHOD} {}{why}",
            doc.method
        )));
    };
    let kind = MethodKind::of(&method);
    let interactive = kind.client_streams() && call.viewer.is_some();
    let talk = Talk {
        url: &address.url,
        fill: &call.fill,
        input: method.input(),
        output: method.output(),
        show_defaults: doc.options.show_defaults,
        viewer: call.viewer.as_ref(),
        started: Instant::now(),
        record: Mutex::default(),
    };
    let texts: Vec<String> = if interactive {
        vec![]
    } else if kind.client_streams() {
        call.raw.clone()
    } else {
        vec![call.raw.first().cloned().unwrap_or_default()]
    };
    let mut ready = Vec::with_capacity(texts.len());
    for (at, text) in texts.iter().enumerate() {
        let message = talk.prepare(text).await.map_err(|refusal| match refusal {
            Refusal::Barred(barred) => CallError::Failed(HttpError::Barred(barred)),
            Refusal::Text(text) if texts.len() > 1 => {
                CallError::NotSent(format!("message {}: {text}", at + 1))
            }
            Refusal::Text(text) => CallError::NotSent(text),
        })?;
        ready.push(message);
    }

    let mut url = address.url.clone();
    url.path = format!(
        "{}/{}/{}",
        address.url.path,
        method.parent_service().full_name(),
        method.name()
    );
    let request = Request {
        method: "POST".into(),
        url: url.clone(),
        headers: head.headers,
        body: Body::empty(),
    };
    let viewer = call.viewer.as_ref();
    let started = Instant::now();
    let expires = deadline.map(|limit| started + limit);
    let late = || HttpError::Timeout {
        limit: deadline.unwrap_or_default(),
        connecting: true,
    };
    let duplex = tokio::select! {
        opened = wire::open(&call.client, request, &options) => opened.map_err(connecting)?,
        () = stopped(viewer) => return Err(CallError::NotSent("canceled while connecting".into())),
        () = until(expires) => return Err(late().into()),
    };
    let Duplex {
        mut upload,
        mut download,
        connection,
        dns,
        tcp,
        tls,
        headers: sent,
    } = duplex;
    talk.tell(Signal::Opened {
        url: &url,
        sent: &sent,
        connection: &connection,
    });

    let max = doc.options.max_message_mb.unwrap_or(DEFAULT_MAX_MB);
    let max = (max > 0).then(|| u64::from(max) << 20);
    let inbox = viewer.filter(|_| interactive).and_then(Viewer::take_inbox);
    let mut ended = {
        let sending = async {
            talk.outgoing(&mut upload, ready, inbox, kind.client_streams())
                .await;
            std::future::pending::<Infallible>().await
        };
        tokio::select! {
            ended = talk.incoming(&mut download, max) => ended,
            never = sending => match never {},
            () = stopped(viewer) => End::new(ClosedBy::You, status::CANCELLED, "you canceled the \
                                                                                call"),
            () = until(expires) => End::new(
                ClosedBy::Deadline,
                status::DEADLINE_EXCEEDED,
                "the deadline passed on the app side",
            ),
        }
    };
    if let Some(error) = ended.failed.take() {
        return Err(error.into());
    }
    if ended.by != ClosedBy::Server {
        upload.cancel();
    }
    talk.notice(&answer::closing(&ended, deadline));

    let total = started.elapsed();
    let record = talk.record.into_inner();
    let record = record.unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut notes = head.notes;
    notes.extend(answer::notes(&record));
    let headers = record.headers.clone();
    let first_byte = record.first_byte;
    let trailers = ended.trailers.clone();
    let body = answer::body(kind, &record);
    let view = answer::outcome(kind, ended, &record, &schema);
    Ok(Answer {
        view: serde_json::to_value(view).unwrap_or_default(),
        body,
        url,
        sent,
        headers,
        trailers,
        connection: Some(connection),
        dns,
        tcp,
        tls,
        first_byte,
        total,
        notes,
    })
}

fn options(base: &SendOptions, own: &GrpcOptions) -> SendOptions {
    SendOptions {
        server_name: Some(own.server_name.trim())
            .filter(|name| !name.is_empty())
            .map(str::to_owned),
        // A stream may stay silent as long as it likes; only the request deadline limits the call.
        timeout: None,
        ..base.clone()
    }
}

async fn schema(
    schemas: &dyn Schemas,
    call: &Call,
    options: &SendOptions,
    address: &WireUrl,
    headers: &Headers,
) -> Result<Arc<Schema>, CallError> {
    let origin = address.origin();
    if let Some(schema) = schemas.find(&origin).map_err(CallError::NotSent)? {
        return Ok(schema);
    }
    let asking = reflect(&call.client, options, address, headers);
    let files = tokio::select! {
        files = asking => files.map_err(unasked)?,
        () = stopped(call.viewer.as_ref()) => {
            return Err(CallError::NotSent("canceled while waiting for the server".into()));
        }
    };
    schemas.keep(&origin, &files);
    Ok(Arc::new(Schema::from_files(&files)))
}

/// Network errors keep their kind, so the app can point at the right fix, as with an untrusted certificate.
fn unasked(failure: ReflectFailure) -> CallError {
    match failure {
        ReflectFailure::Http(error) => CallError::Failed(error),
        ReflectFailure::Connect(error) => connecting(error),
        other => CallError::NotSent(other.to_string()),
    }
}

fn connecting(error: ConnectError) -> CallError {
    match error {
        ConnectError::Http(error) => CallError::Failed(error),
        other => CallError::NotSent(other.to_string()),
    }
}

async fn stopped(viewer: Option<&Viewer>) {
    match viewer {
        Some(viewer) => viewer.stopped().await,
        None => std::future::pending().await,
    }
}

async fn until(moment: Option<Instant>) {
    match moment {
        Some(moment) => tokio::time::sleep_until(moment.into()).await,
        None => std::future::pending().await,
    }
}
