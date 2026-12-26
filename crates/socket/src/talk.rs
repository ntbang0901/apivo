//! Vòng gửi nhận của một kết nối. Đọc và ghi chạy riêng, để gửi được cả khi tin đang về dồn dập.

use std::{
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use bytes::Bytes;
use futures_util::{
    Sink, SinkExt, Stream, StreamExt,
    stream::{SplitSink, SplitStream},
};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    sync::{Notify, mpsc},
    task::JoinHandle,
};
use tokio_tungstenite::{
    WebSocketStream,
    tungstenite::{
        Error, Message,
        error::{CapacityError, ProtocolError},
        protocol::{CloseFrame, frame::coding::CloseCode},
    },
};

/// Số tin nằm chờ người đọc. Đầy thì ngừng đọc từ mạng, không bỏ tin nào.
const QUEUE: usize = 1024;
/// Đã chào đóng mà server không đáp lại trong chừng này thì bỏ kết nối.
const FAREWELL: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClosedBy {
    App,
    Server,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    Message {
        binary: bool,
        data: Bytes,
    },
    Ping(Bytes),
    Pong(Bytes),
    /// Kết nối đóng có lời chào. `code` là `None` khi bên đóng không nói mã.
    Closed {
        code: Option<u16>,
        reason: String,
        by: ClosedBy,
    },
    /// Kết nối đứt ngang, kèm lý do.
    Lost(String),
}

/// Kết nối đã đóng nên không gửi được nữa.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("kết nối đã đóng")]
pub struct Gone;

#[derive(Clone)]
pub struct Handle {
    commands: mpsc::Sender<Message>,
    cut: Arc<Notify>,
    farewell: Farewell,
}

impl Handle {
    pub async fn text(&self, text: String) -> Result<(), Gone> {
        self.send(Message::text(text)).await
    }

    pub async fn binary(&self, data: Bytes) -> Result<(), Gone> {
        self.send(Message::Binary(data)).await
    }

    pub async fn ping(&self, data: Bytes) -> Result<(), Gone> {
        self.send(Message::Ping(data)).await
    }

    /// Chào đóng; kết thúc khi server chào lại.
    pub async fn close(&self, code: u16, reason: String) -> Result<(), Gone> {
        let frame = CloseFrame {
            code: CloseCode::from(code),
            reason: reason.into(),
        };
        self.send(Message::Close(Some(frame))).await
    }

    /// Bỏ kết nối ngay, không chào.
    pub fn cut(&self) {
        give_up(&self.farewell);
        self.cut.notify_one();
    }

    async fn send(&self, message: Message) -> Result<(), Gone> {
        self.commands.send(message).await.map_err(|_| Gone)
    }
}

/// Lời chào đóng app đã gửi, để biết bên nào đóng trước.
type Farewell = Arc<Mutex<Option<(Option<u16>, String)>>>;

/// App tự bỏ kết nối mà không gửi mã.
fn give_up(farewell: &Farewell) {
    let mut said = farewell.lock().unwrap_or_else(PoisonError::into_inner);
    said.get_or_insert_default();
}

/// Chạy kết nối trên task riêng. Kênh trả về kết thúc bằng đúng một `Closed` hoặc `Lost`.
pub fn run<S>(stream: WebSocketStream<S>) -> (Handle, mpsc::Receiver<Notice>)
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let max = stream.get_config().max_message_size.unwrap_or_default();
    let (sink, source) = stream.split();
    let (commands, waiting) = mpsc::channel(QUEUE);
    let (notices, heard) = mpsc::channel(QUEUE);
    let cut = Arc::new(Notify::new());
    let farewell = Farewell::default();
    let writer = tokio::spawn(write(sink, waiting, farewell.clone(), cut.clone()));
    let reading = read(source, notices, writer, farewell.clone(), cut.clone(), max);
    tokio::spawn(reading);
    let handle = Handle {
        commands,
        cut,
        farewell,
    };
    (handle, heard)
}

async fn write<S>(
    mut sink: SplitSink<S, Message>,
    mut waiting: mpsc::Receiver<Message>,
    farewell: Farewell,
    cut: Arc<Notify>,
) where
    S: Sink<Message, Error = Error>,
{
    while let Some(message) = waiting.recv().await {
        let closing = match &message {
            Message::Close(frame) => {
                let said = frame
                    .as_ref()
                    .map(|f| (u16::from(f.code), f.reason.to_string()));
                let (code, reason) = said.unzip();
                *farewell.lock().unwrap_or_else(PoisonError::into_inner) =
                    Some((code, reason.unwrap_or_default()));
                true
            }
            _ => false,
        };
        // Ghi hỏng thì phía đọc cũng thấy kết nối đứt và nói lý do.
        if sink.send(message).await.is_err() {
            return;
        }
        if closing {
            tokio::time::sleep(FAREWELL).await;
            cut.notify_one();
            return;
        }
    }
    // Không còn ai giữ kết nối này.
    give_up(&farewell);
    cut.notify_one();
}

async fn read<S>(
    mut source: SplitStream<S>,
    notices: mpsc::Sender<Notice>,
    writer: JoinHandle<()>,
    farewell: Farewell,
    cut: Arc<Notify>,
    max: usize,
) where
    S: Stream<Item = Result<Message, Error>>,
{
    let sent = |farewell: &Farewell| {
        let farewell = farewell.lock().unwrap_or_else(PoisonError::into_inner);
        farewell.clone()
    };
    let mut theirs = None;
    let listening = async {
        loop {
            let notice = match source.next().await {
                Some(Ok(Message::Text(text))) => Notice::Message {
                    binary: false,
                    data: Bytes::from(text),
                },
                Some(Ok(Message::Binary(data))) => Notice::Message { binary: true, data },
                Some(Ok(Message::Ping(data))) => Notice::Ping(data),
                Some(Ok(Message::Pong(data))) => Notice::Pong(data),
                Some(Ok(Message::Close(frame))) => {
                    let ours = sent(&farewell).is_some();
                    let by = if ours {
                        ClosedBy::App
                    } else {
                        ClosedBy::Server
                    };
                    let code = frame.as_ref().map(|frame| u16::from(frame.code));
                    let reason = frame.map(|frame| frame.reason.to_string());
                    theirs = Some(Notice::Closed {
                        code,
                        reason: reason.unwrap_or_default(),
                        by,
                    });
                    continue;
                }
                Some(Ok(Message::Frame(_))) => continue,
                Some(Err(Error::ConnectionClosed | Error::AlreadyClosed)) | None => break None,
                Some(Err(error)) => break Some(why(&error, max)),
            };
            if notices.send(notice).await.is_err() {
                break None;
            }
        }
    };
    let failed = tokio::select! {
        failed = listening => failed,
        () = cut.notified() => None,
    };
    writer.abort();
    // Đã chào thì đứt ngang sau đó cũng là đóng xong.
    let last = theirs
        .or_else(|| {
            sent(&farewell).map(|(code, reason)| Notice::Closed {
                code,
                reason,
                by: ClosedBy::App,
            })
        })
        .unwrap_or_else(|| Notice::Lost(failed.unwrap_or_else(|| DROPPED.into())));
    let _ = notices.send(last).await;
}

const DROPPED: &str = "server ngắt kết nối mà không chào";

fn why(error: &Error, max: usize) -> String {
    match error {
        Error::Capacity(CapacityError::MessageTooLong { size, .. }) => format!(
            "server gửi một tin {size} byte, quá cỡ tin lớn nhất {max} byte đặt trong Cài đặt"
        ),
        Error::Protocol(ProtocolError::ResetWithoutClosingHandshake) => DROPPED.into(),
        Error::Utf8(_) => "server gửi một tin chữ không phải UTF-8".into(),
        Error::Protocol(reason) => format!("server gửi khung sai chuẩn WebSocket: {reason}"),
        other => format!("kết nối bị đứt: {other}"),
    }
}
