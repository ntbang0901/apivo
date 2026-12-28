use std::{io, path::PathBuf};

use bytes::{Bytes, BytesMut};
use s1post_core::{Body, Part};
use tokio::{fs::File, io::AsyncReadExt};

use crate::HttpError;

const PIECE: usize = 64 * 1024;

/// Reads the request body in small chunks. Files are streamed, not loaded into memory.
pub(crate) struct BodyReader {
    parts: std::vec::IntoIter<Part>,
    current: Source,
}

enum Source {
    Empty,
    Bytes(Bytes),
    File {
        file: File,
        path: PathBuf,
        left: u64,
    },
}

impl BodyReader {
    pub fn new(body: &Body) -> Self {
        Self {
            parts: body.parts().to_vec().into_iter(),
            current: Source::Empty,
        }
    }

    pub async fn next(&mut self) -> Result<Option<Bytes>, HttpError> {
        loop {
            match &mut self.current {
                Source::Bytes(bytes) if !bytes.is_empty() => {
                    return Ok(Some(bytes.split_to(bytes.len().min(PIECE))));
                }
                Source::File { file, path, left } if *left > 0 => {
                    let result = read_piece(file, left).await;
                    return result.map(Some).map_err(|source| HttpError::File {
                        path: path.clone(),
                        source,
                    });
                }
                _ => match self.parts.next() {
                    None => return Ok(None),
                    Some(Part::Bytes(bytes)) => self.current = Source::Bytes(bytes),
                    Some(Part::File { path, len }) => {
                        let file = open(&path, len).await?;
                        self.current = Source::File {
                            file,
                            path,
                            left: len,
                        };
                    }
                },
            }
        }
    }
}

async fn read_piece(file: &mut File, left: &mut u64) -> io::Result<Bytes> {
    let want = (*left).min(PIECE as u64) as usize;
    let mut piece = BytesMut::zeroed(want);
    let got = file.read(&mut piece).await?;
    if got == 0 {
        return Err(io::Error::other(
            "the file got shorter while it was being sent",
        ));
    }
    piece.truncate(got);
    *left -= got as u64;
    // Check before handing over the last chunk: once it is sent, the server considers the request complete.
    if *left == 0 && file.read(&mut [0]).await? > 0 {
        return Err(io::Error::other(
            "the file got longer while it was being sent",
        ));
    }
    Ok(piece.freeze())
}

async fn open(path: &PathBuf, len: u64) -> Result<File, HttpError> {
    let fail = |source| HttpError::File {
        path: path.clone(),
        source,
    };
    let file = File::open(path).await.map_err(fail)?;
    let now = file.metadata().await.map_err(fail)?.len();
    if now != len {
        let reason =
            format!("the file is now {now} bytes, but was {len} bytes when the send was prepared");
        return Err(fail(io::Error::other(reason)));
    }
    Ok(file)
}

/// Checks every file of the body up front, so errors show before connecting to the server.
pub(crate) async fn check_files(body: &Body) -> Result<(), HttpError> {
    for part in body.parts() {
        if let Part::File { path, len } = part {
            open(path, *len).await?;
        }
    }
    Ok(())
}
