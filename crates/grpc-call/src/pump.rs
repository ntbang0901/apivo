//! Một stream đang mở: chiều gửi và chiều nhận chạy song song, cùng ghi vào một sổ.

use std::{
    collections::{BTreeSet, VecDeque},
    sync::{Mutex, MutexGuard, PoisonError},
    time::Instant,
};

use bytes::Bytes;
use prost_reflect::MessageDescriptor;
use s1post_core::{Headers, WireUrl};
use s1post_grpc::{
    frame::{self, FrameError, Frames},
    json, status,
};
use s1post_http::{Barred, Download, HttpError, Upload};
use s1post_runner::call::{Fill, Say, Signal, Viewer};
use tokio::sync::mpsc;

use crate::{view::ClosedBy, wire};

/// Body của kết quả giữ nhiều nhất chừng này tin và chừng này byte, bỏ tin cũ nhất.
const KEPT_MESSAGES: usize = 1000;
const KEPT_BYTES: usize = 50 << 20;
/// Tin lớn hơn thế này được đổi sang JSON ở luồng riêng để không nghẽn việc khác.
const BIG: usize = 1 << 20;

/// Vì sao một tin không gửi được.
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

/// Một tin đã thay biến và đã đổi sang protobuf.
pub struct Ready {
    pub text: String,
    pub data: Vec<u8>,
}

/// Những gì đã qua stream tới lúc này. Đọc được cả khi lời gọi bị hủy giữa chừng.
#[derive(Default)]
pub struct Record {
    pub sent: u32,
    pub sent_bytes: u64,
    pub received: u32,
    pub received_bytes: u64,
    pub kept: VecDeque<String>,
    kept_bytes: usize,
    pub dropped: u32,
    /// Số field server gửi mà định nghĩa không có.
    pub unknown: BTreeSet<u32>,
    pub headers: Headers,
    pub first_byte: Option<std::time::Duration>,
}

/// Lời gọi kết thúc ra sao.
pub struct End {
    pub code: u32,
    pub message: String,
    pub details: Vec<u8>,
    pub trailers: Headers,
    pub by: ClosedBy,
    /// Kết nối hỏng ở tầng TLS: lời gọi coi như không tới được server.
    pub failed: Option<HttpError>,
}

impl End {
    pub fn new(by: ClosedBy, code: u32, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            details: vec![],
            trailers: Headers::new(),
            by,
            failed: None,
        }
    }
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

    /// Thay biến, xét két rồi đổi chữ của một tin sang protobuf. Ô trống là tin rỗng.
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
                "tin nhắn sai ở dòng {}, cột {}: {}",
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

    /// Gửi các tin soạn sẵn, rồi nhận lệnh từ `inbox`; không có `inbox` thì báo gửi xong luôn.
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
                    Err(refusal) => self.notice(&format!("không gửi tin: {refusal}")),
                }
            }
        }
        upload.finish();
        if streams {
            self.notice("Bạn kết thúc gửi");
        }
    }

    pub async fn incoming(&self, download: &mut Download, max: Option<u64>) -> End {
        let (status_code, headers) = match download.head().await {
            Ok(head) => head,
            Err(error) => return self.lost(error),
        };
        self.record().first_byte = Some(self.started.elapsed());
        if wire::reported(&headers).is_some() {
            // Server từ chối ngay: mọi thứ nằm trong một bộ header.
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
                "tin cuối bị cắt giữa chừng",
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

    async fn took(&self, data: Bytes) -> Result<(), String> {
        let size = data.len();
        let options = json::Options {
            show_defaults: self.show_defaults,
        };
        let written = if size > BIG {
            let output = self.output.clone();
            let writing = tokio::task::spawn_blocking(move || json::write(&output, &data, options));
            writing.await.map_err(|error| error.to_string())??
        } else {
            json::write(&self.output, &data, options)?
        };
        self.tell(Signal::Message {
            outgoing: false,
            text: &written.text,
            size: size as u64,
        });
        let mut record = self.record();
        record.received += 1;
        record.received_bytes += size as u64;
        record.unknown.extend(written.unknown);
        record.kept_bytes += written.text.len();
        record.kept.push_back(written.text);
        while record.kept.len() > KEPT_MESSAGES
            || (record.kept_bytes > KEPT_BYTES && record.kept.len() > 1)
        {
            let gone = record.kept.pop_front().map_or(0, |text| text.len());
            record.kept_bytes -= gone;
            record.dropped += 1;
        }
        Ok(())
    }
}

/// Tách phần trạng thái khỏi metadata khi server gửi chung một bộ header.
fn split(headers: &Headers) -> (Headers, Headers) {
    let mut trailers = Headers::new();
    let mut metadata = Headers::new();
    for header in headers.iter() {
        let target = if header.name.starts_with("grpc-") {
            &mut trailers
        } else {
            &mut metadata
        };
        target.push(&header.name, &header.value);
    }
    (trailers, metadata)
}

fn end(trailers: Headers) -> End {
    let Some(reported) = wire::reported(&trailers) else {
        let mut end = End::new(
            ClosedBy::Server,
            status::UNKNOWN,
            "server kết thúc mà không gửi trạng thái",
        );
        end.trailers = trailers;
        return end;
    };
    End {
        code: reported.code,
        message: reported.message,
        details: reported.details,
        trailers,
        by: ClosedBy::Server,
        failed: None,
    }
}
