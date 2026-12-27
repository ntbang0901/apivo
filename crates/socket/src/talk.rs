//! Vòng gửi nhận của một kết nối. Đọc và ghi chạy riêng, để gửi được cả khi tin đang về dồn dập.

use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError},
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
/// Hai bên đã chào xong mà server chưa ngắt TCP thì chờ thêm chừng này.
const PARTING: Duration = Duration::from_secs(1);
/// RFC 6455 mục 5.5: khung điều khiển mang nhiều nhất 125 byte, khung đóng mất 2 byte cho mã.
const MOST_PING: usize = 125;
const MOST_REASON: usize = MOST_PING - 2;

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
    /// Mạng đứt ngang, kèm lý do.
    Lost(String),
    /// Server gửi thứ sai chuẩn nên app bỏ kết nối.
    Broken(String),
    /// Server gửi một tin lớn hơn mức chịu nhận, tính bằng byte.
    TooBig {
        size: usize,
        max: usize,
    },
}

/// Kết nối đã đóng nên không gửi được nữa.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("kết nối đã đóng")]
pub struct Gone;

/// Vì sao một khung điều khiển không gửi đi được.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum Refused {
    #[error(transparent)]
    Gone(#[from] Gone),
    #[error("ping chỉ mang được {MOST_PING} byte, nội dung này dài {0} byte")]
    PingTooLong(usize),
    #[error("lý do đóng chỉ dài được {MOST_REASON} byte, lý do này dài {0} byte")]
    ReasonTooLong(usize),
    #[error("không gửi được mã đóng {0}: dùng 1000 hoặc một mã từ 3000 tới 4999")]
    Code(u16),
}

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

    pub async fn ping(&self, data: Bytes) -> Result<(), Refused> {
        if data.len() > MOST_PING {
            return Err(Refused::PingTooLong(data.len()));
        }
        Ok(self.send(Message::Ping(data)).await?)
    }

    /// Chào đóng sau những tin đang chờ; kết thúc khi server chào lại hoặc đã chờ đủ lâu.
    pub async fn close(&self, number: u16, reason: String) -> Result<(), Refused> {
        let code = CloseCode::from(number);
        if !code.is_allowed() {
            return Err(Refused::Code(number));
        }
        if reason.len() > MOST_REASON {
            return Err(Refused::ReasonTooLong(reason.len()));
        }
        {
            let mut said = lock(&self.farewell);
            if said.is_some() {
                return Err(Gone.into());
            }
            *said = Some((Some(number), reason.clone()));
        }
        // Đếm từ lúc này chứ không từ lúc ghi xong: server ngừng đọc thì lời chào không bao giờ
        // ghi xong.
        let cut = Arc::clone(&self.cut);
        tokio::spawn(async move {
            tokio::time::sleep(FAREWELL).await;
            cut.notify_one();
        });
        let frame = CloseFrame {
            code,
            reason: reason.into(),
        };
        let sent = self.commands.send(Message::Close(Some(frame))).await;
        Ok(sent.map_err(|_| Gone)?)
    }

    /// Bỏ kết nối ngay, không chào.
    pub fn cut(&self) {
        give_up(&self.farewell);
        self.cut.notify_one();
    }

    async fn send(&self, message: Message) -> Result<(), Gone> {
        if lock(&self.farewell).is_some() {
            return Err(Gone);
        }
        self.commands.send(message).await.map_err(|_| Gone)
    }
}

/// Mã và lý do đóng của app, để biết bên nào đóng trước.
type Goodbye = (Option<u16>, String);
type Farewell = Arc<Mutex<Option<Goodbye>>>;

fn lock(farewell: &Farewell) -> MutexGuard<'_, Option<Goodbye>> {
    farewell.lock().unwrap_or_else(PoisonError::into_inner)
}

/// App tự bỏ kết nối mà không gửi mã.
fn give_up(farewell: &Farewell) {
    lock(farewell).get_or_insert_default();
}

/// Chạy kết nối trên task riêng. Kênh trả về kết thúc bằng đúng một `Closed`, `Lost`, `Broken` hoặc
/// `TooBig`.
pub fn run<S>(stream: WebSocketStream<S>) -> (Handle, mpsc::Receiver<Notice>)
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let (sink, source) = stream.split();
    let (commands, waiting) = mpsc::channel(QUEUE);
    let (notices, heard) = mpsc::channel(QUEUE);
    let cut = Arc::new(Notify::new());
    let farewell = Farewell::default();
    let writer = tokio::spawn(write(sink, waiting, farewell.clone(), cut.clone()));
    let reading = read(
        source,
        notices,
        commands.downgrade(),
        writer,
        farewell.clone(),
        cut.clone(),
    );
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
        let closing = message.is_close();
        // Ghi hỏng thì phía đọc cũng thấy kết nối đứt và nói lý do.
        if sink.send(message).await.is_err() || closing {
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
    commands: mpsc::WeakSender<Message>,
    mut writer: JoinHandle<()>,
    farewell: Farewell,
    cut: Arc<Notify>,
) where
    S: Stream<Item = Result<Message, Error>>,
{
    let mut theirs = None;
    let listening = async {
        loop {
            // Lần đọc sau lời chào của server cũng là lúc lời đáp của app được ghi ra.
            let heard = match &theirs {
                None => source.next().await,
                Some(_) => match tokio::time::timeout(PARTING, source.next()).await {
                    Ok(heard) => heard,
                    Err(_) => break None,
                },
            };
            let notice = match heard {
                Some(Ok(Message::Text(text))) => Notice::Message {
                    binary: false,
                    data: Bytes::from(text),
                },
                Some(Ok(Message::Binary(data))) => Notice::Message { binary: true, data },
                Some(Ok(Message::Ping(data))) => Notice::Ping(data),
                Some(Ok(Message::Pong(data))) => Notice::Pong(data),
                Some(Ok(Message::Close(frame))) => {
                    let ours = lock(&farewell).is_some();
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
                Some(Err(error)) => break Some(error),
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
    // RFC 6455 mục 7.1.7: bỏ kết nối vì bên kia sai thì nên nói mã, để server ghi lại được vì sao.
    if theirs.is_none()
        && let Some(code) = failed.as_ref().and_then(complaint)
        && let Some(commands) = commands.upgrade()
    {
        let frame = CloseFrame {
            code,
            reason: "".into(),
        };
        let told = async {
            let _ = commands.send(Message::Close(Some(frame))).await;
            let _ = (&mut writer).await;
        };
        let _ = tokio::time::timeout(PARTING, told).await;
    }
    writer.abort();
    let failed = failed.as_ref().map(why);
    // Đã chào thì đứt ngang sau đó cũng là đóng xong.
    let last = theirs
        .or_else(|| {
            lock(&farewell)
                .clone()
                .map(|(code, reason)| Notice::Closed {
                    code,
                    reason,
                    by: ClosedBy::App,
                })
        })
        .unwrap_or_else(|| failed.unwrap_or_else(|| Notice::Lost(DROPPED.into())));
    let _ = notices.send(last).await;
}

/// Mã nói với server rằng nó gửi sai. `None` khi kết nối đã đứt.
fn complaint(error: &Error) -> Option<CloseCode> {
    match error {
        Error::Capacity(CapacityError::MessageTooLong { .. }) => Some(CloseCode::Size),
        Error::Utf8(_) => Some(CloseCode::Invalid),
        Error::Protocol(ProtocolError::ResetWithoutClosingHandshake) => None,
        Error::Protocol(_) => Some(CloseCode::Protocol),
        _ => None,
    }
}

const DROPPED: &str = "server không nói lý do";

fn why(error: &Error) -> Notice {
    match error {
        &Error::Capacity(CapacityError::MessageTooLong { size, max_size }) => Notice::TooBig {
            size,
            max: max_size,
        },
        Error::Protocol(ProtocolError::ResetWithoutClosingHandshake) => {
            Notice::Lost(DROPPED.into())
        }
        Error::Utf8(_) => Notice::Broken("server gửi một tin chữ không phải UTF-8".into()),
        Error::Protocol(reason) => {
            Notice::Broken(format!("server gửi khung sai chuẩn WebSocket: {reason}"))
        }
        other => Notice::Lost(format!("kết nối bị đứt: {other}")),
    }
}
