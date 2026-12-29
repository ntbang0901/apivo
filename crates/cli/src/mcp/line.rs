//! The private line to the running app.

#[cfg(unix)]
pub(super) use unix::{Line, send};

#[cfg(not(unix))]
pub(super) use other::{Line, send};

use apivo_service::Outcome;

/// Only Unix has a line to the app, so elsewhere two of these never happen.
#[cfg_attr(not(unix), allow(dead_code))]
pub(super) enum Heard {
    Answer(Outcome),
    /// No app is listening, so the call runs here.
    NoApp,
    /// The app went away before answering.
    Lost,
}

#[cfg(unix)]
mod unix {
    use std::path::Path;

    use apivo_agent::wire::{Answer, Call};
    use tokio::{
        io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
        net::UnixStream,
        sync::mpsc::UnboundedSender,
    };

    use super::Heard;

    /// A connection held open so the app knows the agent is alive.
    pub(crate) struct Line(UnixStream);

    impl Line {
        pub fn is_open(&self) -> bool {
            let mut byte = [0; 1];
            // Nothing to read yet means the app still holds its end.
            matches!(
                self.0.try_read(&mut byte),
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock
            )
        }

        pub async fn open(socket: &Path, call: &Call) -> Option<Self> {
            let mut stream = connect(socket).await?;
            write(&mut stream, call).await.ok()?;
            Some(Self(stream))
        }
    }

    /// Only an app running as this user is trusted: anyone could have taken the path.
    async fn connect(socket: &Path) -> Option<UnixStream> {
        let stream = UnixStream::connect(socket).await.ok()?;
        let peer = stream.peer_cred().ok()?;
        (peer.uid() == rustix::process::getuid().as_raw()).then_some(stream)
    }

    async fn write(stream: &mut UnixStream, call: &Call) -> std::io::Result<()> {
        let mut line = serde_json::to_string(call)?;
        line.push('\n');
        stream.write_all(line.as_bytes()).await
    }

    /// One call over one connection. Dropping the future closes it, which cancels the call.
    pub(crate) async fn send(
        socket: &Path,
        call: &Call,
        progress: &UnboundedSender<String>,
    ) -> Heard {
        let Some(mut stream) = connect(socket).await else {
            return Heard::NoApp;
        };
        if write(&mut stream, call).await.is_err() {
            return Heard::NoApp;
        }
        let mut lines = BufReader::new(stream).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            match serde_json::from_str(&line) {
                Ok(Answer::Progress(text)) => {
                    let _ = progress.send(text);
                }
                Ok(Answer::Result(outcome)) => return Heard::Answer(outcome),
                Err(_) => break,
            }
        }
        Heard::Lost
    }
}

#[cfg(not(unix))]
mod other {
    use std::path::Path;

    use apivo_agent::wire::Call;
    use tokio::sync::mpsc::UnboundedSender;

    use super::Heard;

    pub(crate) struct Line;

    impl Line {
        pub fn is_open(&self) -> bool {
            false
        }

        pub async fn open(_: &Path, _: &Call) -> Option<Self> {
            None
        }
    }

    pub(crate) async fn send(_: &Path, _: &Call, _: &UnboundedSender<String>) -> Heard {
        Heard::NoApp
    }
}
