//! The send and receive loop of one connection. Reading and writing run apart, so sending works while messages pour in.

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

/// Messages waiting for the reader. When full, reading from the network stops; no message is dropped.
const QUEUE: usize = 1024;
/// A close was sent and the server did not reply within this time: drop the connection.
const FAREWELL: Duration = Duration::from_secs(5);
/// Both sides said goodbye but the server has not cut TCP: wait this much longer.
const PARTING: Duration = Duration::from_secs(1);
/// RFC 6455 section 5.5: a control frame carries at most 125 bytes, and a close frame spends 2 on the code.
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
    /// Closed with a goodbye. `code` is `None` when the closing side gave none.
    Closed {
        code: Option<u16>,
        reason: String,
        by: ClosedBy,
    },
    /// The network dropped, with the reason.
    Lost(String),
    /// The server sent something invalid, so the connection was dropped.
    Broken(String),
    /// The server sent a message larger than accepted, in bytes.
    TooBig {
        size: usize,
        max: usize,
    },
}

/// The connection is closed, so nothing more can be sent.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("the connection is closed")]
pub struct Gone;

/// Why a control frame could not be sent.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum Refused {
    #[error(transparent)]
    Gone(#[from] Gone),
    #[error("a ping carries at most {MOST_PING} bytes, and this one has {0}")]
    PingTooLong(usize),
    #[error("a close reason can be at most {MOST_REASON} bytes, and this one has {0}")]
    ReasonTooLong(usize),
    #[error("close code {0} cannot be sent; use 1000 or a code from 3000 to 4999")]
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

    /// Says goodbye after the queued messages; ends when the server replies or enough time has passed.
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
        // Counted from now, not from when it is written: if the server stops reading, the goodbye never
        // finishes writing.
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

    /// Drops the connection at once, without a goodbye.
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

/// The app's close code and reason, to know which side closed first.
type Goodbye = (Option<u16>, String);
type Farewell = Arc<Mutex<Option<Goodbye>>>;

fn lock(farewell: &Farewell) -> MutexGuard<'_, Option<Goodbye>> {
    farewell.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The app dropped the connection without sending a code.
fn give_up(farewell: &Farewell) {
    lock(farewell).get_or_insert_default();
}

/// Runs the connection on its own task. The returned channel ends with exactly one `Closed`, `Lost`, `Broken` or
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
        // When writing fails, the reading side sees the connection drop too and gives the reason.
        if sink.send(message).await.is_err() || closing {
            return;
        }
    }
    // Nobody holds this connection anymore.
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
            // The read after the server's goodbye is also when the app's reply gets written.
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
    // RFC 6455 section 7.1.7: when dropping because the other side is wrong, send a code so the server can log why.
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
    // Once goodbye was said, a drop afterwards still counts as closed.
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

/// The code telling the server what it sent wrong. `None` when the connection is already gone.
fn complaint(error: &Error) -> Option<CloseCode> {
    match error {
        Error::Capacity(CapacityError::MessageTooLong { .. }) => Some(CloseCode::Size),
        Error::Utf8(_) => Some(CloseCode::Invalid),
        Error::Protocol(ProtocolError::ResetWithoutClosingHandshake) => None,
        Error::Protocol(_) => Some(CloseCode::Protocol),
        _ => None,
    }
}

const DROPPED: &str = "the server gave no reason";

fn why(error: &Error) -> Notice {
    match error {
        &Error::Capacity(CapacityError::MessageTooLong { size, max_size }) => Notice::TooBig {
            size,
            max: max_size,
        },
        Error::Protocol(ProtocolError::ResetWithoutClosingHandshake) => {
            Notice::Lost(DROPPED.into())
        }
        Error::Utf8(_) => Notice::Broken("the server sent a text message that is not UTF-8".into()),
        Error::Protocol(reason) => Notice::Broken(format!(
            "the server sent an invalid WebSocket frame: {reason}"
        )),
        other => Notice::Lost(format!("the connection was lost: {other}")),
    }
}
