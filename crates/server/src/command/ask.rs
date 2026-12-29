//! Questions to the person at the terminal, asked on stdin so they work under `docker compose run`.

use std::io::{self, BufRead, Write};

use crate::door::error::Trouble;

pub fn say(text: &str) {
    let mut out = io::stderr();
    let _ = out.write_all(text.as_bytes()).and_then(|()| out.flush());
}

fn cancelled() -> Trouble {
    Trouble::invalid("setup was cancelled; nothing was written")
}

/// One line without its line ending. Ctrl-C has to be awaited here: as the first process of a
/// container the program would otherwise ignore it.
async fn read() -> Result<String, Trouble> {
    let (answer, answered) = tokio::sync::oneshot::channel();
    // A plain thread, not the runtime's: an unfinished read must not keep the program alive.
    std::thread::spawn(move || {
        let mut text = String::new();
        let read = io::stdin().lock().read_line(&mut text);
        let line = read
            .is_ok_and(|bytes| bytes > 0)
            .then(|| text.trim_end_matches(['\r', '\n']).to_owned());
        let _ = answer.send(line);
    });
    tokio::select! {
        line = answered => line.ok().flatten().ok_or_else(cancelled),
        _ = tokio::signal::ctrl_c() => Err(cancelled()),
    }
}

pub async fn line(prompt: &str) -> Result<String, Trouble> {
    say(prompt);
    read().await
}

/// Like [`line`], without showing what is typed.
#[cfg(unix)]
pub async fn hidden(prompt: &str) -> Result<String, Trouble> {
    let quiet = Quiet::start()?;
    say(prompt);
    let typed = read().await;
    drop(quiet);
    say("\n");
    typed
}

#[cfg(not(unix))]
pub async fn hidden(_: &str) -> Result<String, Trouble> {
    Err(Trouble::invalid(
        "typing cannot be hidden on this system; pass --password-stdin",
    ))
}

/// Echo off until dropped.
#[cfg(unix)]
struct Quiet(rustix::termios::Termios);

#[cfg(unix)]
impl Quiet {
    fn start() -> Result<Self, Trouble> {
        use rustix::termios::{LocalModes, OptionalActions, tcgetattr, tcsetattr};
        let wrong = |error| Trouble::invalid(format!("could not hide typing: {error}"));
        let before = tcgetattr(io::stdin()).map_err(wrong)?;
        let mut quiet = before.clone();
        quiet.local_modes.remove(LocalModes::ECHO);
        tcsetattr(io::stdin(), OptionalActions::Now, &quiet).map_err(wrong)?;
        Ok(Self(before))
    }
}

#[cfg(unix)]
impl Drop for Quiet {
    fn drop(&mut self) {
        use rustix::termios::{OptionalActions, tcsetattr};
        let _ = tcsetattr(io::stdin(), OptionalActions::Now, &self.0);
    }
}
