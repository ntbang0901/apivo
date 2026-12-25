//! Đọc response và đưa body vào sink.

use std::time::Instant;

use bytes::{Bytes, BytesMut};
use s1post_core::{Headers, Response};
use tokio::io::{AsyncRead, AsyncReadExt};

use super::{
    HeadReader,
    chunked::{Chunked, Step},
    framing::{self, Length},
};
use crate::{
    HttpError, Progress, SendOptions,
    gate::Gate,
    net::{read_error, was_reset},
    sink::BodySink,
    trace::Trace,
};

const READ: usize = 64 * 1024;
/// Chặn server gửi 1xx không dứt.
const MAX_INTERIM: usize = 1000;

/// Trả về kết nối còn dùng tiếp được không, xét theo phía response.
pub(super) async fn receive(
    reader: &mut (impl AsyncRead + Unpin),
    buf: &mut BytesMut,
    method: &str,
    host: &str,
    options: &SendOptions,
    gate: &Gate,
    trace: &Trace,
) -> Result<bool, HttpError> {
    let mut heads = HeadReader::new(options.lenient, options.max_headers);
    let mut interim = 0;
    let head = loop {
        if let Some(head) = heads.next(buf)? {
            if head.status / 100 != 1 || head.status == 101 {
                break head;
            }
            if head.status == 100 {
                gate.open();
            }
            interim += 1;
            if interim > MAX_INTERIM {
                return Err(HttpError::Protocol("quá nhiều response 1xx".into()));
            }
            let started = (!buf.is_empty()).then(Instant::now);
            trace.with(|c| c.first_byte = started);
            continue;
        }
        if fill(reader, buf, host, trace).await? == 0 {
            return Err(HttpError::Closed);
        }
    };
    gate.refuse();

    let framed = framing::of(method, &head)?;
    if let Some(observer) = &options.observer {
        observer.on_progress(Progress::Started {
            status: head.status,
            headers: head.headers.clone(),
        });
    }
    let sink = BodySink::new(&head.headers, options.max_body, options.observer.clone());
    trace.with(|c| {
        c.sink = Some(sink);
        c.response = Some(Response {
            status: head.status,
            reason: head.reason,
            version: head.version,
            headers: head.headers,
            trailers: Headers::new(),
            body: Bytes::new(),
            header_bytes: head.len as u64,
            body_bytes: 0,
            decode_error: None,
        });
    });

    let mut chunked = Chunked::new(options.lenient);
    let mut left = match framed.length {
        Length::None => 0,
        Length::Known(length) => length,
        Length::Chunked | Length::UntilClose => u64::MAX,
    };
    while left > 0 {
        let data = if framed.length == Length::Chunked {
            match chunked.next(buf)? {
                Step::Data(data) => data,
                Step::NeedMore => Bytes::new(),
                Step::Done(trailers) => {
                    trace.with(|c| {
                        if let Some(response) = &mut c.response {
                            response.trailers = trailers;
                        }
                    });
                    break;
                }
            }
        } else {
            let take = left.min(buf.len() as u64) as usize;
            if framed.length != Length::UntilClose {
                left -= take as u64;
            }
            buf.split_to(take).freeze()
        };
        if !data.is_empty() {
            push(trace, &data)?;
        } else if fill(reader, buf, host, trace).await? == 0 {
            if framed.length == Length::UntilClose {
                break;
            }
            return Err(HttpError::Closed);
        }
    }
    end(trace)?;
    Ok(framed.keep_alive)
}

async fn fill(
    reader: &mut (impl AsyncRead + Unpin),
    buf: &mut BytesMut,
    host: &str,
    trace: &Trace,
) -> Result<usize, HttpError> {
    buf.reserve(READ);
    let got = reader.read_buf(buf).await.map_err(|error| {
        trace.with(|c| c.reset |= was_reset(&error));
        read_error(error, host)
    })?;
    if got > 0 {
        trace.with(|c| {
            c.heard = true;
            c.first_byte.get_or_insert_with(Instant::now);
        });
    }
    Ok(got)
}

pub(crate) fn push(trace: &Trace, data: &[u8]) -> Result<(), HttpError> {
    trace
        .with(|c| Some(c.sink.as_mut()?.push(data)))
        .unwrap_or(Ok(()))
}

pub(crate) fn end(trace: &Trace) -> Result<(), HttpError> {
    trace
        .with(|c| Some(c.sink.as_mut()?.end()))
        .unwrap_or(Ok(()))
}
