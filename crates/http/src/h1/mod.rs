//! One request and response on an HTTP/1.1 connection.

mod chunked;
mod framing;
mod head;
mod receive;
#[cfg(test)]
mod tests;

use std::{
    future::poll_fn,
    io,
    pin::{Pin, pin},
    task::{Context, Poll, Waker},
    time::Instant,
};

use bytes::BytesMut;
use s1post_core::Headers;
use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt, ReadBuf};

pub(crate) use head::{HeadReader, text};
pub(crate) use receive::{end, push};

use crate::{
    HttpError, SendOptions,
    body::BodyReader,
    failure::{Advice, Failure},
    gate::Gate,
    net::{BoxIo, closed_before_arrival, was_reset},
    prepare::{Framing, Outgoing},
    trace::Trace,
};
use receive::receive;

/// Bodies smaller than this go in the same write as the headers, saving a packet.
const JOIN: usize = 16 * 1024;

pub(crate) struct H1 {
    io: BoxIo,
    buf: BytesMut,
}

pub(crate) struct Job<'a> {
    pub method: &'a str,
    /// The second part of the first line: the path, or the full URL when going through a proxy.
    pub target: &'a str,
    pub outgoing: &'a Outgoing,
    pub body: BodyReader,
    pub options: &'a SendOptions,
    pub host: &'a str,
    /// When the connection drops, find out whether the server got the request before resending it.
    pub careful: bool,
}

/// The first line and headers, byte for byte as they will be sent.
pub(crate) fn head_bytes(method: &str, target: &str, headers: &Headers) -> Vec<u8> {
    let mut out = format!("{method} {target} HTTP/1.1\r\n").into_bytes();
    for header in headers {
        out.extend_from_slice(header.name.as_bytes());
        out.extend_from_slice(b": ");
        out.extend_from_slice(header.value.as_bytes());
        out.extend_from_slice(b"\r\n");
    }
    out.extend_from_slice(b"\r\n");
    out
}

enum SendFail {
    /// Could not read our own body: the whole request has to be abandoned.
    Source(HttpError),
    /// The server takes no more. It may already have answered, so keep reading.
    Wire,
}

impl H1 {
    pub fn new(io: BoxIo) -> Self {
        Self {
            io,
            buf: BytesMut::new(),
        }
    }

    /// Whether an idle connection is still usable. Data arriving while idle also means broken.
    pub fn is_idle(&mut self) -> bool {
        // Try reading first, because TLS also sends packets that are not data, such as session tickets or key updates.
        let mut byte = [0; 1];
        let mut byte = ReadBuf::new(&mut byte);
        let mut cx = Context::from_waker(Waker::noop());
        let read = Pin::new(&mut self.io).poll_read(&mut cx, &mut byte);
        self.buf.is_empty() && read.is_pending()
    }

    /// Returns the connection when it can still be used.
    pub async fn exchange(self, job: Job<'_>, trace: &Trace) -> Result<Option<Self>, Failure> {
        let Self { io, mut buf } = self;
        let (mut reader, mut writer) = tokio::io::split(io);
        let gate = Gate::new(job.outgoing.expect_continue);
        let keep_alive = job.outgoing.keep_alive;
        trace.send();

        let mut sent_all = false;
        let received = {
            let head = head_bytes(job.method, job.target, &job.outgoing.headers);
            let framing = job.outgoing.framing;
            let mut sending = pin!(transmit(&mut writer, head, job.body, framing, &gate, trace));
            let mut receiving = pin!(receive(
                &mut reader,
                &mut buf,
                job.method,
                job.host,
                job.options,
                &gate,
                trace
            ));
            let mut active = true;
            // Read and write at the same time: the server may answer before it has the whole body, or
            // answer while receiving, and then only writing without reading deadlocks both sides.
            poll_fn(|cx| {
                if active && let Poll::Ready(result) = sending.as_mut().poll(cx) {
                    active = false;
                    match result {
                        Ok(complete) => sent_all = complete,
                        Err(SendFail::Source(error)) => return Poll::Ready(Err(error)),
                        Err(SendFail::Wire) => {}
                    }
                }
                receiving.as_mut().poll(cx)
            })
            .await
        };
        let io = reader.unsplit(writer);
        match received {
            Ok(received) => {
                if received.whole
                    && let Some(warning) = left_over(&buf, trace)
                {
                    trace.warn(warning);
                }
                let status = trace.with(|c| c.response.as_ref().map(|response| response.status));
                if status == Some(101)
                    && let Some(upgrade) = &job.options.upgrade
                {
                    upgrade.hand_over(io, buf);
                    return Ok(None);
                }
                let reusable = received.whole
                    && received.keep_alive
                    && keep_alive
                    && sent_all
                    && buf.is_empty();
                Ok(reusable.then_some(Self { io, buf }))
            }
            Err(error) => {
                let advice = advice(&error, &io, job.careful, trace).await;
                Err(Failure { error, advice })
            }
        }
    }
}

/// The server declared a Content-Length shorter than the body, or sent a body where none is allowed.
fn left_over(buf: &[u8], trace: &Trace) -> Option<String> {
    // Some old servers send one extra blank line, not worth mentioning.
    let extra = !buf.iter().all(|b| matches!(b, b'\r' | b'\n'));
    let status = trace.with(|c| c.response.as_ref().map(|response| response.status));
    (extra && status != Some(101)).then(|| {
        format!(
            "the server sent at least {} extra bytes after the body; Content-Length may be wrong",
            buf.len()
        )
    })
}

async fn advice(error: &HttpError, io: &BoxIo, careful: bool, trace: &Trace) -> Advice {
    // An RST without a FIN before it says nothing: the server may have received and processed the
    // request before cutting the connection.
    let unclear = trace.with(|c| c.heard || c.reset);
    match error {
        HttpError::Closed if careful && !unclear && closed_before_arrival(io.socket()).await => {
            Advice::Stale
        }
        HttpError::Closed | HttpError::Io(_) | HttpError::Tls { .. } => Advice::Unknown,
        _ => Advice::GiveUp,
    }
}

/// Returns whether the whole request was sent.
async fn transmit(
    writer: &mut (impl AsyncWrite + Unpin),
    mut out: Vec<u8>,
    mut body: BodyReader,
    framing: Framing,
    gate: &Gate,
    trace: &Trace,
) -> Result<bool, SendFail> {
    let wire = |error: io::Error| {
        trace.with(|c| c.reset |= was_reset(&error));
        SendFail::Wire
    };
    if gate.is_closed() {
        write_all(writer, &out, trace).await.map_err(wire)?;
        writer.flush().await.map_err(wire)?;
        out.clear();
        if !gate.wait().await {
            return Ok(false);
        }
    }
    while let Some(piece) = body.next().await.map_err(SendFail::Source)? {
        if framing == Framing::Chunked {
            out.extend_from_slice(format!("{:x}\r\n", piece.len()).as_bytes());
            out.extend_from_slice(&piece);
            out.extend_from_slice(b"\r\n");
        } else if out.len() + piece.len() <= JOIN {
            out.extend_from_slice(&piece);
            trace.with(|c| c.request.body_bytes += piece.len() as u64);
            continue;
        } else {
            write_all(writer, &out, trace).await.map_err(wire)?;
            out.clear();
            out.extend_from_slice(&piece);
        }
        write_all(writer, &out, trace).await.map_err(wire)?;
        out.clear();
        trace.with(|c| c.request.body_bytes += piece.len() as u64);
    }
    if framing == Framing::Chunked {
        out.extend_from_slice(b"0\r\n\r\n");
    }
    write_all(writer, &out, trace).await.map_err(wire)?;
    writer.flush().await.map_err(wire)?;
    trace.with(|c| c.sent = Some(Instant::now()));
    Ok(true)
}

/// Writes everything, noting each time the other side takes more.
async fn write_all(
    writer: &mut (impl AsyncWrite + Unpin),
    mut data: &[u8],
    trace: &Trace,
) -> io::Result<()> {
    while !data.is_empty() {
        let written = writer.write(data).await?;
        if written == 0 {
            return Err(io::ErrorKind::WriteZero.into());
        }
        trace.touch();
        data = &data[written..];
    }
    Ok(())
}
