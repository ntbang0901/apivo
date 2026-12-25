use bytes::BytesMut;

use super::{
    chunked::{Chunked, Step},
    head::HeadReader,
};
use crate::HttpError;

/// Header về từng byte một: chỉ được báo đủ ở đúng byte cuối, và không ăn lẹm vào body.
#[test]
fn head_completes_exactly_at_the_blank_line() {
    let raw = b"\r\nHTTP/1.1 200 OK\r\nX: 1\r\n\r\n\r\nbody";
    let mut reader = HeadReader::new(false, None);
    let mut buf = BytesMut::new();
    for (at, byte) in raw.iter().enumerate() {
        buf.extend_from_slice(&[*byte]);
        if let Some(head) = reader.next(&mut buf).unwrap() {
            assert_eq!(at + 1, raw.len() - "\r\nbody".len());
            assert_eq!(head.len, at + 1);
            assert!(buf.is_empty());
            return;
        }
    }
    panic!("không nhận ra hết header");
}

#[test]
fn greeting_explains_what_is_on_the_other_side() {
    let says = |bytes: &[u8]| {
        let mut buf = BytesMut::from(bytes);
        match HeadReader::new(false, None).next(&mut buf) {
            Err(HttpError::Protocol(reason)) => reason,
            other => panic!("{other:?}"),
        }
    };
    assert!(says(&[0x15, 3, 1, 0, 2, 2]).contains("https://"));
    assert!(says(&[0, 0, 18, 4, 0]).contains("HTTP/2"));
    assert!(says(b"220 ftp").contains("không nói HTTP"));
}

#[test]
fn chunk_boundaries_can_fall_anywhere() {
    let raw = b"3;x=1\r\nabc\r\n00a\r\n0123456789\r\n0\r\nT: v\r\n\r\nNEXT";
    for step in 1..raw.len() {
        let mut chunked = Chunked::new(false);
        let (mut buf, mut body) = (BytesMut::new(), vec![]);
        let mut pieces = raw.chunks(step);
        let trailers = loop {
            match chunked.next(&mut buf).unwrap() {
                Step::Data(data) => body.extend_from_slice(&data),
                Step::NeedMore => buf.extend_from_slice(pieces.next().unwrap()),
                Step::Done(trailers) => break trailers,
            }
        };
        assert_eq!(body, b"abc0123456789");
        assert_eq!(trailers.get("t"), Some("v"));
        assert!(b"NEXT".starts_with(&buf), "phần sau body phải còn nguyên");
    }
}
