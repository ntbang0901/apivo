//! Reads the response and feeds the body into the sink.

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
    redirect,
    sink::BodySink,
    trace::Trace,
};

const READ: usize = 64 * 1024;
/// Stops a server that sends 1xx forever.
const MAX_INTERIM: usize = 1000;

pub(super) struct Received {
    /// The body was read to the end.
    pub whole: bool,
    /// Whether the connection can be reused, as far as the response is concerned.
    pub keep_alive: bool,
}

pub(super) async fn receive(
    reader: &mut (impl AsyncRead + Unpin),
    buf: &mut BytesMut,
    method: &str,
    host: &str,
    options: &SendOptions,
    gate: &Gate,
    trace: &Trace,
) -> Result<Received, HttpError> {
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
                return Err(HttpError::Protocol("too many 1xx responses".into()));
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
    let skim = redirect::skim(head.status, &head.headers, options);
    let limit = redirect::body_limit(skim.as_ref(), options);
    let sink = BodySink::new(&head.headers, limit, options.observer.clone());
    let response = Response {
        status: head.status,
        reason: head.reason,
        version: head.version,
        headers: head.headers,
        trailers: Headers::new(),
        body: Bytes::new(),
        header_bytes: head.len as u64,
        body_bytes: 0,
        decode_error: None,
    };
    trace.answer(response, sink);

    let reading = read_body(reader, buf, framed.length, options.lenient, host, trace);
    let whole = match skim {
        None => reading.await.map(|()| true)?,
        Some(skim) => skim.whole(reading).await,
    };
    Ok(Received {
        whole,
        keep_alive: framed.keep_alive,
    })
}

async fn read_body(
    reader: &mut (impl AsyncRead + Unpin),
    buf: &mut BytesMut,
    length: Length,
    lenient: bool,
    host: &str,
    trace: &Trace,
) -> Result<(), HttpError> {
    let mut chunked = Chunked::new(lenient);
    let mut left = match length {
        Length::None => 0,
        Length::Known(length) => length,
        Length::Chunked | Length::UntilClose => u64::MAX,
    };
    while left > 0 {
        let data = if length == Length::Chunked {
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
            if length != Length::UntilClose {
                left -= take as u64;
            }
            buf.split_to(take).freeze()
        };
        if !data.is_empty() {
            push(trace, &data)?;
        } else if fill(reader, buf, host, trace).await? == 0 {
            if length == Length::UntilClose {
                break;
            }
            return Err(HttpError::Closed);
        }
    }
    end(trace)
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
        trace.touch();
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
