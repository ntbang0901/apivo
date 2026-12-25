use std::{io, path::PathBuf};

use bytes::{Bytes, BytesMut};
use s1post_core::{Body, Part};
use tokio::{fs::File, io::AsyncReadExt};

use crate::HttpError;

const PIECE: usize = 64 * 1024;

/// Đọc body của request thành từng đoạn nhỏ. File được đọc dần, không nạp hết vào bộ nhớ.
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
        return Err(io::Error::other("file ngắn đi trong lúc đang gửi"));
    }
    piece.truncate(got);
    *left -= got as u64;
    // Kiểm tra trước khi giao đoạn cuối: giao xong rồi thì server đã coi request là đủ.
    if *left == 0 && file.read(&mut [0]).await? > 0 {
        return Err(io::Error::other("file dài ra trong lúc đang gửi"));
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
        let reason = format!("file dài {now} byte, lúc chuẩn bị gửi là {len} byte");
        return Err(fail(io::Error::other(reason)));
    }
    Ok(file)
}

/// Xem trước mọi file của body, để lỗi hiện ra trước khi nối tới server.
pub(crate) async fn check_files(body: &Body) -> Result<(), HttpError> {
    for part in body.parts() {
        if let Part::File { path, len } = part {
            open(path, *len).await?;
        }
    }
    Ok(())
}
