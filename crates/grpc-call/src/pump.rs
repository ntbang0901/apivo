//! An open stream: sending and receiving run in parallel and both write into one record.

use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    time::Instant,
};

use bytes::Bytes;
use prost_reflect::MessageDescriptor;
use s1post_core::WireUrl;
use s1post_grpc::{
    frame::{self, FrameError, Frames},
    json, status,
};
use s1post_http::{Barred, Download, HttpError, Upload};
use s1post_runner::call::{Fill, Say, Signal, Viewer};
use tokio::sync::mpsc;

use crate::{
    record::{End, Record, end, split},
    view::ClosedBy,
    wire,
};

/// Messages larger than this are converted to JSON on their own thread so other work is not stalled.
const BIG: usize = 1 << 20;

/// Why a message could not be sent.
#[derive(Debug)]
pub enum Refusal {
    Text(String),
    Barred(Barred),
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Text(text) => f.write_str(text),
            Self::Barred(barred) => write!(f, "{}", HttpError::Barred(barred.clone())),
        }
    }
}

/// A message with variables substituted and converted to protobuf.
pub struct Ready {
    pub text: String,
    pub data: Vec<u8>,
}

pub struct Talk<'a> {
    pub url: &'a WireUrl,
    pub fill: &'a Fill,
    pub input: MessageDescriptor,
    pub output: MessageDescriptor,
    pub show_defaults: bool,
    pub viewer: Option<&'a Viewer>,
    pub started: Instant,
    pub record: Mutex<Record>,
}

impl Talk<'_> {
    pub fn record(&self) -> MutexGuard<'_, Record> {
        self.record.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn tell(&self, signal: Signal<'_>) {
        if let Some(viewer) = self.viewer {
            viewer.tell(signal);
        }
    }

    pub fn notice(&self, text: &str) {
        self.tell(Signal::Notice(text));
    }

    /// Substitutes variables, checks the vault, then converts the text of a message to protobuf. An empty field is an empty message.
    pub async fn prepare(&self, raw: &str) -> Result<Ready, Refusal> {
        let filled = self.fill.text(raw).await.map_err(Refusal::Text)?;
        filled.items.check(self.url).map_err(Refusal::Barred)?;
        let text = if filled.text.trim().is_empty() {
            "{}".to_owned()
        } else {
            filled.text
        };
        let data = json::read(&self.input, &text).map_err(|error| {
            Refusal::Text(format!(
                "the message is wrong at line {}, column {}: {}",
                error.line, error.column, error.text
            ))
        })?;
        Ok(Ready { text, data })
    }

    async fn send(&self, upload: &mut Upload, ready: Ready) -> bool {
        let size = ready.data.len() as u64;
        if !upload.send(frame::encode(&ready.data)).await {
            return false;
        }
        {
            let mut record = self.record();
            record.sent += 1;
            record.sent_bytes += size;
        }
        self.tell(Signal::Message {
            outgoing: true,
            text: &ready.text,
            size,
        });
        true
    }

    /// Sends the prepared messages, then takes commands from `inbox`; without `inbox` it reports the end of sending at once.
    pub async fn outgoing(
        &self,
        upload: &mut Upload,
        ready: Vec<Ready>,
        inbox: Option<mpsc::UnboundedReceiver<Say>>,
        streams: bool,
    ) {
        for message in ready {
            if !self.send(upload, message).await {
                return;
            }
        }
        if let Some(mut inbox) = inbox {
            while let Some(Say::Message(raw)) = inbox.recv().await {
                match self.prepare(&raw).await {
                    Ok(message) => {
                        if !self.send(upload, message).await {
                            return;
                        }
                    }
                    Err(refusal) => self.notice(&format!("message not sent: {refusal}")),
                }
            }
        }
        upload.finish();
        if streams {
            self.notice("You finished sending");
        }
    }

    pub async fn incoming(&self, download: &mut Download, max: Option<u64>) -> End {
        let (status_code, headers) = match download.head().await {
            Ok(head) => head,
            Err(error) => return self.lost(error),
        };
        self.record().first_byte = Some(self.started.elapsed());
        if wire::reported(&headers).is_some() {
            // The server refused right away: everything is in one set of headers.
            let (trailers, metadata) = split(&headers);
            self.record().headers = metadata;
            return end(trailers);
        }
        self.record().headers = headers.clone();
        if let Some(problem) = wire::not_grpc(status_code, &headers) {
            return End::new(ClosedBy::Server, status::from_http(status_code), problem);
        }
        self.tell(Signal::Answered { headers: &headers });
        let mut frames = Frames::new(max, headers.get("grpc-encoding"));
        loop {
            let data = match download.data().await {
                Ok(Some(data)) => data,
                Ok(None) => break,
                Err(error) => return self.lost(error),
            };
            frames.push(&data);
            loop {
                let failed = match frames.next_message() {
                    Ok(Some(message)) => self.took(message).await.err(),
                    Ok(None) => break,
                    Err(error @ FrameError::TooLarge { .. }) => {
                        let text = error.to_string();
                        return End::new(ClosedBy::App, status::RESOURCE_EXHAUSTED, text);
                    }
                    Err(error) => Some(error.to_string()),
                };
                if let Some(reason) = failed {
                    return End::new(ClosedBy::App, status::INTERNAL, reason);
                }
            }
        }
        let ended = match download.trailers().await {
            Ok(trailers) => end(trailers),
            Err(error) => return self.lost(error),
        };
        if ended.code == status::OK && frames.is_partial() {
            return End::new(
                ClosedBy::Server,
                status::INTERNAL,
                "the last message was cut off",
            );
        }
        ended
    }

    fn lost(&self, error: HttpError) -> End {
        let answered = self.record().first_byte.is_some();
        let known = wire::silent_server(&error, self.url.is_tls()).filter(|_| !answered);
        let message = known.map_or_else(|| error.to_string(), str::to_owned);
        let mut end = End::new(ClosedBy::Network, status::UNAVAILABLE, message);
        if !answered && matches!(error, HttpError::Tls { .. }) {
            end.failed = Some(error);
        }
        end
    }

    /// A message that does not match the definitions is no reason to close the stream: the local definitions may be
    /// old, and the user still needs to see what the server sends.
    async fn took(&self, data: Bytes) -> Result<(), String> {
        let size = data.len() as u64;
        let options = json::Options {
            show_defaults: self.show_defaults,
        };
        let output = self.output.clone();
        let read = move || {
            json::write(&output, &data, options).map_err(|reason| {
                let text = json::undecoded(&output, &data, &reason);
                let unknown = Default::default();
                json::Written { text, unknown }
            })
        };
        let written = if size > BIG as u64 {
            let reading = tokio::task::spawn_blocking(read);
            reading.await.map_err(|error| error.to_string())?
        } else {
            read()
        };
        let undecoded = written.is_err();
        let written = written.unwrap_or_else(|raw| raw);
        self.tell(Signal::Message {
            outgoing: false,
            text: &written.text,
            size,
        });
        let mut record = self.record();
        record.undecoded += u32::from(undecoded);
        record.keep(written, size);
        Ok(())
    }
}
