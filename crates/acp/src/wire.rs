//! Lines in and out, with the limits that keep a broken or hostile agent from filling memory.

use std::{collections::VecDeque, io, time::Duration};

use serde::Serialize;
use serde_json::Value;
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, BufReader},
    time::Instant,
};
use ts_rs::TS;

pub(crate) const LONGEST_LINE: usize = 16 * 1024 * 1024;
const MOST_PER_SECOND: usize = 200;
const BAD_IN_A_ROW: u32 = 20;

/// Why nothing more will come from an agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Closed {
    /// It ended, or closed its output.
    Exited,
    /// One line was longer than the limit.
    TooLong,
    /// More messages in a second than the limit.
    TooFast,
    /// Line after line that is not the protocol.
    NotProtocol,
}

pub(crate) struct Lines<R> {
    reader: BufReader<R>,
    bad: u32,
    recent: VecDeque<Instant>,
}

pub(crate) enum Line {
    Message(Value),
    /// Not a message; kept for the log.
    Bad(String),
}

impl<R: AsyncRead + Unpin> Lines<R> {
    pub fn new(reader: R) -> Self {
        Self {
            reader: BufReader::new(reader),
            bad: 0,
            recent: VecDeque::new(),
        }
    }

    /// The next message. `counted` turns the rate limit on: an agent replaying a whole conversation
    /// is meant to be fast.
    pub async fn next(&mut self, counted: impl Fn() -> bool) -> Result<Line, Closed> {
        loop {
            let line = self.read().await?;
            if line.iter().all(u8::is_ascii_whitespace) {
                continue;
            }
            if counted() {
                self.count()?;
            }
            return match serde_json::from_slice::<Value>(&line) {
                Ok(message) if message.is_object() => {
                    self.bad = 0;
                    Ok(Line::Message(message))
                }
                _ => {
                    self.bad += 1;
                    if self.bad >= BAD_IN_A_ROW {
                        return Err(Closed::NotProtocol);
                    }
                    let start = &line[..line.len().min(200)];
                    Ok(Line::Bad(String::from_utf8_lossy(start).trim().to_owned()))
                }
            };
        }
    }

    fn count(&mut self) -> Result<(), Closed> {
        let now = Instant::now();
        self.recent.push_back(now);
        while let Some(first) = self.recent.front()
            && now.duration_since(*first) >= Duration::from_secs(1)
        {
            self.recent.pop_front();
        }
        match self.recent.len() > MOST_PER_SECOND {
            true => Err(Closed::TooFast),
            false => Ok(()),
        }
    }

    async fn read(&mut self) -> Result<Vec<u8>, Closed> {
        let mut line = Vec::new();
        loop {
            let chunk = self
                .reader
                .fill_buf()
                .await
                .map_err(|_: io::Error| Closed::Exited)?;
            if chunk.is_empty() {
                return Err(Closed::Exited);
            }
            let end = chunk.iter().position(|byte| *byte == b'\n');
            let take = end.map_or(chunk.len(), |at| at + 1);
            if line.len() + take > LONGEST_LINE {
                return Err(Closed::TooLong);
            }
            line.extend_from_slice(&chunk[..take]);
            self.reader.consume(take);
            if end.is_some() {
                return Ok(line);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn all(text: Vec<u8>, counted: bool) -> (usize, usize, Closed) {
        let mut lines = Lines::new(&text[..]);
        let (mut good, mut bad) = (0, 0);
        loop {
            match lines.next(|| counted).await {
                Ok(Line::Message(_)) => good += 1,
                Ok(Line::Bad(_)) => bad += 1,
                Err(closed) => return (good, bad, closed),
            }
        }
    }

    #[tokio::test]
    async fn a_line_that_is_not_json_is_skipped_and_reading_goes_on() {
        let text = b"{}\nwarning: something\n\n[1]\n{}\n".to_vec();
        assert_eq!(all(text, true).await, (2, 2, Closed::Exited));
    }

    #[tokio::test]
    async fn twenty_bad_lines_in_a_row_end_it_but_scattered_ones_do_not() {
        let scattered = "no\n{}\n".repeat(30).into_bytes();
        assert_eq!(all(scattered, false).await, (30, 30, Closed::Exited));
        let solid = "no\n".repeat(30).into_bytes();
        assert_eq!(all(solid, false).await, (0, 19, Closed::NotProtocol));
    }

    #[tokio::test]
    async fn an_endless_line_is_refused() {
        let text = vec![b'x'; LONGEST_LINE + 1];
        assert_eq!(all(text, false).await, (0, 0, Closed::TooLong));
    }

    #[tokio::test(start_paused = true)]
    async fn a_flood_ends_it_unless_it_is_a_replay() {
        let text = "{}\n".repeat(500).into_bytes();
        assert_eq!(all(text.clone(), true).await, (200, 0, Closed::TooFast));
        assert_eq!(all(text, false).await, (500, 0, Closed::Exited));
    }
}
