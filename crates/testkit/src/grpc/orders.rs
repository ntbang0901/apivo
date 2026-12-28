//! Answers the methods of `shop.v1.Orders`.

use std::{io::Write, sync::Arc, time::Duration};

use base64::{Engine, engine::general_purpose::STANDARD};
use bytes::{BufMut, Bytes, BytesMut};
use flate2::{Compression, write::GzEncoder};
use h2::{RecvStream, SendStream, server::SendResponse};
use http::{HeaderMap, HeaderName, HeaderValue, Request, Response};
use prost_reflect::{DynamicMessage, MapKey, ReflectMessage, Value, prost::Message};
use s1post_grpc::{Schema, Sources, frame::Frames};

use super::{GrpcCall, State, reflection};

/// Receiving side of a stream, which also records what arrived.
struct Incoming {
    state: Arc<State>,
    at: usize,
    body: RecvStream,
    frames: Frames,
}

impl Incoming {
    async fn next(&mut self) -> Option<Bytes> {
        loop {
            if let Ok(Some(message)) = self.frames.next_message() {
                self.state.calls()[self.at].messages.push(message.clone());
                return Some(message);
            }
            match self.body.data().await {
                Some(Ok(data)) => {
                    let _ = self.body.flow_control().release_capacity(data.len());
                    self.frames.push(&data);
                }
                Some(Err(_)) => {
                    self.state.calls()[self.at].cancelled = true;
                    return None;
                }
                None => {
                    self.state.calls()[self.at].finished = true;
                    return None;
                }
            }
        }
    }
}

/// Replying side.
struct Outgoing {
    stream: SendStream<Bytes>,
    gzip: bool,
    split: bool,
}

impl Outgoing {
    fn send(&mut self, message: &[u8]) -> bool {
        let data = if self.gzip {
            let mut packed = GzEncoder::new(vec![], Compression::default());
            let _ = packed.write_all(message);
            packed.finish().unwrap_or_default()
        } else {
            message.to_vec()
        };
        let mut framed = BytesMut::new();
        framed.put_u8(u8::from(self.gzip));
        framed.put_u32(data.len() as u32);
        framed.extend_from_slice(&data);
        let mut framed = framed.freeze();
        while self.split && framed.len() > 1 {
            if self.stream.send_data(framed.split_to(1), false).is_err() {
                return false;
            }
        }
        self.stream.send_data(framed, false).is_ok()
    }

    fn close(mut self, code: u32, message: &str) {
        let mut trailers = status(code, message);
        put(&mut trailers, "x-cost", "1");
        // Non-ASCII on purpose here and in the refusal details, to exercise header decoding.
        put(&mut trailers, "x-trace-bin", &STANDARD.encode("dấu vết"));
        let _ = self.stream.send_trailers(trailers);
    }
}

pub(super) fn put(headers: &mut HeaderMap, name: &str, value: &str) {
    if let (Ok(name), Ok(value)) = (HeaderName::try_from(name), HeaderValue::try_from(value)) {
        headers.insert(name, value);
    }
}

fn status(code: u32, message: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    put(&mut headers, "grpc-status", &code.to_string());
    if !message.is_empty() {
        let encoded: String = message
            .bytes()
            .map(|byte| match byte {
                b' '..=b'~' if byte != b'%' => char::from(byte).to_string(),
                other => format!("%{other:02X}"),
            })
            .collect();
        put(&mut headers, "grpc-message", &encoded);
    }
    headers
}

/// Refuses right away: the status is in the headers and there is no body.
fn refuse(mut respond: SendResponse<Bytes>, mut headers: HeaderMap) {
    put(&mut headers, "content-type", "application/grpc");
    let mut response = Response::new(());
    *response.headers_mut() = headers;
    let _ = respond.send_response(response, true);
}

pub(super) async fn handle(
    state: Arc<State>,
    request: Request<RecvStream>,
    mut respond: SendResponse<Bytes>,
) {
    let (head, body) = request.into_parts();
    let path = head.uri.path().to_owned();
    let headers: Vec<(String, String)> = head
        .headers
        .iter()
        .map(|(name, value)| {
            let value = String::from_utf8_lossy(value.as_bytes()).into_owned();
            (name.as_str().to_owned(), value)
        })
        .collect();
    let has = |name: &str| head.headers.contains_key(name);
    let (gzip, split) = (has("x-gzip"), has("x-split"));
    let pause = head.headers.get("x-pause-ms");
    let pause = pause.and_then(|value| value.to_str().ok()?.parse().ok());
    let logged_in = has("authorization");
    let refused = head.headers.get("x-refuse");
    let refused: Option<u32> = refused.and_then(|value| value.to_str().ok()?.parse().ok());
    let at = {
        let mut calls = state.calls();
        calls.push(GrpcCall {
            path: path.clone(),
            headers,
            ..GrpcCall::default()
        });
        calls.len() - 1
    };
    let mut incoming = Incoming {
        state: state.clone(),
        at,
        body,
        frames: Frames::new(None, None),
    };

    let reflecting = reflection::version(&path);
    if let Some(version) = reflecting
        && let Some(code) = reflection::refusal(state.setup.reflect, version, logged_in)
    {
        return refuse(respond, status(code, ""));
    }
    let method = path.strip_prefix("/shop.v1.Orders/");
    if reflecting.is_none() && method.is_none() {
        return refuse(respond, status(12, "unknown method"));
    }
    if let Some(code) = refused.filter(|_| method.is_some()) {
        return refuse(respond, status(code, ""));
    }
    if method == Some("Refuse") {
        incoming.next().await;
        return refuse(respond, refusal_with_details());
    }

    let mut response = Response::new(());
    let fields = response.headers_mut();
    put(fields, "content-type", "application/grpc");
    put(fields, "x-server", "shop");
    if gzip {
        put(fields, "grpc-encoding", "gzip");
    }
    // A real server usually sends headers only once it has something to answer.
    let first = if method == Some("Wait") || reflecting.is_some() {
        None
    } else {
        incoming.next().await
    };
    let Ok(stream) = respond.send_response(response, false) else {
        return;
    };
    let mut out = Outgoing {
        stream,
        gzip,
        split,
    };

    if reflecting.is_some() {
        while let Some(question) = incoming.next().await {
            out.send(&reflection::answer(&state, &question));
        }
        return out.close(0, "");
    }
    match method.unwrap_or_default() {
        "Echo" => {
            if let Some(message) = first {
                out.send(&message);
            }
            while incoming.next().await.is_some() {}
        }
        "Old" => {
            out.send(b"\x0a\x02t2\x10\x05");
        }
        "Collect" => {
            let mut count = 0;
            let mut last = first;
            while let Some(message) = last {
                count += 1;
                last = incoming.next().await;
                if last.is_none() {
                    out.send(&with_id(&state.schema, &message, count));
                }
            }
        }
        "Spread" => {
            let message = first.unwrap_or_default();
            for number in 1..=cash(&state.schema, &message) {
                if !out.send(&with_id(&state.schema, &message, number)) {
                    break;
                }
                if let Some(millis) = pause {
                    tokio::time::sleep(Duration::from_millis(millis)).await;
                }
                if out.stream.capacity() == 0 && number % 100 == 0 {
                    tokio::task::yield_now().await;
                }
            }
        }
        "Chat" => {
            let mut next = first;
            while let Some(message) = next {
                out.send(&message);
                next = incoming.next().await;
            }
        }
        "Wait" => {
            let cancelled = std::future::poll_fn(|cx| out.stream.poll_reset(cx));
            if cancelled.await.is_ok() {
                state.calls()[at].cancelled = true;
            }
            return;
        }
        _ => return out.close(12, "unknown method"),
    }
    if state.calls()[at].cancelled {
        return;
    }
    out.close(0, "");
}

fn order(schema: &Schema, data: &[u8]) -> Option<DynamicMessage> {
    DynamicMessage::decode(schema.message("shop.v1.Order")?, data).ok()
}

/// The `cash` field: `Spread` sends the message back that many times.
fn cash(schema: &Schema, data: &[u8]) -> i64 {
    let value = order(schema, data).and_then(|order| {
        let cash = order.get_field_by_name("cash")?;
        cash.as_i32()
    });
    value.map_or(0, i64::from)
}

/// The same order with its id changed to `id`.
fn with_id(schema: &Schema, data: &[u8], id: i64) -> Vec<u8> {
    let Some(mut order) = order(schema, data) else {
        return data.to_vec();
    };
    order.set_field_by_name("id", Value::I64(id));
    order.encode_to_vec()
}

/// A root file whose only job is to pull in the standard error types shipped with the compiler.
struct Errors;

impl Sources for Errors {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        let text = "syntax = \"proto3\"; import \"google/rpc/error_details.proto\";";
        (path == "errors.proto").then(|| text.as_bytes().to_vec())
    }
}

/// An error with a `google.rpc.Status` carrying `BadRequest` and `ErrorInfo`.
pub(super) fn refusal_with_details() -> HeaderMap {
    let files = ["errors.proto".to_owned()];
    let types = Schema::compile(&Errors, &files, &[]).expect("standard error protos");
    let make = |name: &str, fields: &[(&str, Value)]| {
        let kind = types.message(name).expect("a known type");
        let mut message = DynamicMessage::new(kind);
        for (field, value) in fields {
            message.set_field_by_name(field, value.clone());
        }
        message
    };
    let text = |text: &str| Value::String(text.to_owned());
    let violation = make(
        "google.rpc.BadRequest.FieldViolation",
        &[
            ("field", text("id")),
            ("description", text("phải lớn hơn 0")),
        ],
    );
    let bad = make(
        "google.rpc.BadRequest",
        &[(
            "field_violations",
            Value::List(vec![Value::Message(violation)]),
        )],
    );
    let metadata = [(MapKey::String("shop".into()), text("1"))];
    let info = make(
        "google.rpc.ErrorInfo",
        &[
            ("reason", text("ORDER_INVALID")),
            ("domain", text("shop.test")),
            ("metadata", Value::Map(metadata.into_iter().collect())),
        ],
    );
    let packed: Vec<u8> = [bad, info]
        .iter()
        .flat_map(|detail| {
            let url = format!("type.googleapis.com/{}", detail.descriptor().full_name());
            // Field 3 of `Status` is `repeated Any details`.
            let any = prost_types::Any {
                type_url: url,
                value: detail.encode_to_vec(),
            };
            field(0x1a, &any.encode_to_vec())
        })
        .collect();
    let message = "thiếu mã đơn";
    let mut data = vec![0x08, 3];
    data.extend(field(0x12, message.as_bytes()));
    data.extend(packed);
    let mut headers = status(3, message);
    put(
        &mut headers,
        "grpc-status-details-bin",
        &STANDARD.encode(data),
    );
    headers
}

/// A protobuf field of bytes type.
fn field(tag: u8, data: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    prost::encoding::encode_varint(data.len() as u64, &mut out);
    out.extend_from_slice(data);
    out
}
