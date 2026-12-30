//! Fetches a large file a piece at a time, so it never has to fit in memory.

use std::time::Duration;

use apivo_core::{Headers, Response};

use crate::{LIMIT, Remote, RemoteError, read};

/// How much is asked for at once. Must stay under what one answer may hold.
pub const PIECE: u64 = 8 * 1024 * 1024;

#[derive(Debug)]
pub struct Piece {
    pub bytes: Vec<u8>,
    /// Size of the whole file.
    pub total: u64,
    /// The file's name on the server.
    pub name: String,
    /// When the server made it, Unix milliseconds.
    pub made_at: Option<i64>,
}

impl Remote {
    /// The bytes of `path` from `from`, at most [`PIECE`] of them.
    pub async fn piece(&self, path: &str, from: u64) -> Result<Piece, RemoteError> {
        let mut extra = Headers::new();
        extra.push("Range", format!("bytes={from}-{}", from + PIECE - 1));
        let wait: Duration = LIMIT * 4;
        let response = self.exchange("GET", path, None, extra, wait).await?;
        piece(&response, from)
    }
}

fn piece(response: &Response, from: u64) -> Result<Piece, RemoteError> {
    if !matches!(response.status, 200 | 206) {
        read::<serde_json::Value>(response)?;
        return Err(RemoteError::Broken);
    }
    let header = |name: &str| response.headers.get(name);
    let total = match header("content-range") {
        Some(range) => {
            let (got, total) = range
                .strip_prefix("bytes ")
                .and_then(|range| range.split_once('/'))
                .ok_or(RemoteError::Broken)?;
            // A proxy that answers with another part would corrupt the copy.
            if got.split_once('-').map(|(start, _)| start) != Some(from.to_string().as_str()) {
                return Err(RemoteError::Broken);
            }
            total.parse().map_err(|_| RemoteError::Broken)?
        }
        None if from == 0 => response.body.len() as u64,
        None => return Err(RemoteError::Broken),
    };
    let name = header("content-disposition")
        .and_then(|value| value.split_once("filename=\""))
        .and_then(|(_, rest)| rest.split_once('"'))
        .map(|(name, _)| name.to_owned())
        .ok_or(RemoteError::Broken)?;
    Ok(Piece {
        bytes: response.body.to_vec(),
        total,
        name,
        made_at: header("x-apivo-backup-at").and_then(|at| at.parse().ok()),
    })
}
