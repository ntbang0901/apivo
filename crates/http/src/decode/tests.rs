use std::io::Write;

use flate2::{Compression, GzBuilder, write};

use super::*;

const BROTLI: &[u8] = &[
    0x1b, 0x94, 0x01, 0xf8, 0x9d, 0x09, 0x76, 0x8c, 0x64, 0x44, 0xb2, 0xb2, 0x3b, 0x46, 0xf5, 0x86,
    0xd7, 0x74, 0xa0, 0xba, 0xbf, 0x7a, 0x0c, 0x2d, 0x2d, 0x5c, 0x82, 0xb8, 0x0d, 0x97, 0x2a, 0x04,
    0x86, 0x02, 0x01, 0x5a, 0x70, 0xe1, 0x0d,
];
/// 200 MB of zeros compresses to a few hundred bytes.
const BROTLI_BOMB: &[u8] = &[
    0xcb, 0xff, 0xff, 0x3f, 0xf8, 0x27, 0x00, 0xe2, 0xb1, 0x40, 0x20, 0xf7, 0xfe, 0x8f, 0xff, 0xff,
    0x7f, 0xf0, 0x4f, 0x00, 0xc4, 0x61, 0x11, 0x80, 0xee, 0xfd, 0x1f, 0xff, 0xff, 0xff, 0xe0, 0x9f,
    0x00, 0x88, 0xc3, 0x02, 0x00, 0xdd, 0xfb, 0x3f, 0xfe, 0xff, 0xff, 0xc1, 0x3f, 0x01, 0x10, 0x87,
    0x05, 0x00, 0xba, 0xf7, 0x7f, 0xfc, 0xff, 0xff, 0x83, 0x7f, 0x02, 0x20, 0x0e, 0x0b, 0x00, 0x74,
    0xef, 0xff, 0xf8, 0xff, 0xff, 0x07, 0xff, 0x04, 0x40, 0x1c, 0x16, 0x00, 0xe8, 0xde, 0xff, 0xf1,
    0xff, 0xff, 0x0f, 0xfe, 0x09, 0x80, 0x38, 0x2c, 0x00, 0xd0, 0xbd, 0xff, 0xe3, 0xff, 0xff, 0x1f,
    0xfc, 0x13, 0x00, 0x71, 0x58, 0x00, 0xa0, 0x7b, 0xff, 0xc7, 0xff, 0xff, 0x3f, 0xf8, 0x27, 0x00,
    0xe2, 0xb0, 0x00, 0x40, 0xf7, 0xfe, 0x8f, 0xff, 0xff, 0x7f, 0xf0, 0x4f, 0x00, 0xc4, 0x61, 0x01,
    0x80, 0xee, 0xfd, 0x1f, 0xff, 0xff, 0xff, 0xe0, 0x9f, 0x00, 0x88, 0xc3, 0x02, 0x00, 0xdd, 0xfb,
    0x3f, 0xfe, 0xff, 0xff, 0xc1, 0x3f, 0x01, 0x10, 0x87, 0x05, 0x00, 0xba, 0xf7, 0x7f, 0xfc, 0xff,
    0xff, 0x83, 0x7f, 0x02, 0x20, 0x0e, 0x0b, 0x00, 0x74, 0xef, 0xff, 0xf8, 0xff, 0xff, 0x07, 0xff,
    0x04, 0x40, 0x1c, 0x16, 0x00, 0xe8, 0xde, 0xff, 0xf1, 0xff, 0xff, 0x0f, 0xfe, 0x09, 0x80, 0x38,
    0x2c, 0x00, 0xd0, 0xbd, 0xff, 0xe3, 0xff, 0xff, 0x1f, 0xfc, 0x13, 0x00, 0x71, 0x58, 0x00, 0xa0,
    0x7b, 0xff, 0xc7, 0xff, 0xff, 0x3f, 0xf8, 0x27, 0x00, 0xe2, 0xb0, 0x00, 0x40, 0xf7, 0xfe, 0x8f,
    0xff, 0xff, 0x7f, 0xf0, 0x4f, 0x00, 0xc4, 0x61, 0x01, 0x80, 0xee, 0xfd, 0x1f, 0xff, 0xff, 0xff,
    0xe0, 0x9f, 0x00, 0x88, 0xc3, 0x02, 0x00, 0xdd, 0xfb, 0x3f, 0xfe, 0xff, 0xff, 0xc1, 0x3f, 0x01,
    0x10, 0x87, 0x05, 0x00, 0xba, 0xf7, 0x7f, 0xfc, 0xff, 0xff, 0x83, 0x7f, 0x02, 0x20, 0x0e, 0x0b,
    0x00, 0x74, 0xef, 0xff, 0xf8, 0xff, 0xff, 0x07, 0xff, 0x04, 0x40, 0x1c, 0x16, 0x00, 0xe8, 0xde,
    0xff, 0xf1, 0xff, 0xff, 0x0f, 0xfe, 0x09, 0x80, 0x38, 0x2c, 0x00, 0xd0, 0xbd, 0xff, 0xe3, 0xff,
    0xff, 0x1f, 0xfc, 0x13, 0x00, 0x71, 0x58, 0x00, 0xa0, 0x7b, 0xff, 0x97, 0xff, 0xff, 0x7f, 0xf8,
    0x27, 0x00, 0xe2, 0xb0, 0x00, 0x40, 0xf7, 0xfe, 0x0f,
];

/// A 101,895 byte JSON with 1500 lines. There is no br compressor in Rust here, so Node compressed the file beforehand.
const BROTLI_JSON: &[u8] = include_bytes!("../../tests/fixtures/large.json.br");

fn text() -> Vec<u8> {
    format!("{}hết", "xin chào ".repeat(40)).into_bytes()
}

fn gzip(data: &[u8]) -> Vec<u8> {
    let mut encoder = write::GzEncoder::new(vec![], Compression::default());
    encoder.write_all(data).unwrap();
    encoder.finish().unwrap()
}

fn zlib(data: &[u8]) -> Vec<u8> {
    let mut encoder = write::ZlibEncoder::new(vec![], Compression::default());
    encoder.write_all(data).unwrap();
    encoder.finish().unwrap()
}

fn raw_deflate(data: &[u8]) -> Vec<u8> {
    let mut encoder = write::DeflateEncoder::new(vec![], Compression::default());
    encoder.write_all(data).unwrap();
    encoder.finish().unwrap()
}

fn zstd(data: &[u8]) -> Vec<u8> {
    let mut out = vec![0; zstd_safe::compress_bound(data.len())];
    let len = zstd_safe::compress(&mut out[..], data, 3).unwrap();
    out.truncate(len);
    out
}

/// Decompresses in pieces of `step` bytes.
fn decode(coding: &str, data: &[u8], step: usize) -> Result<Vec<u8>, String> {
    let headers = [("Content-Encoding", coding)].into_iter().collect();
    let mut decoder = Decoder::for_headers(&headers)?.expect("compressed");
    let mut all = vec![];
    for piece in data.chunks(step) {
        let result = decoder.push(piece, &mut |out| {
            all.extend_from_slice(out);
            Ok(())
        });
        if let Err(DecodeFail::Corrupt(reason)) = result {
            return Err(reason);
        }
    }
    decoder.finish().map(|()| all)
}

#[test]
fn every_coding_survives_any_chunk_size() {
    for (coding, data) in [
        ("gzip", gzip(&text())),
        ("X-GZIP", gzip(&text())),
        ("deflate", zlib(&text())),
        ("deflate", raw_deflate(&text())),
        ("br", BROTLI.to_vec()),
        ("zstd", zstd(&text())),
        ("identity, gzip", gzip(&text())),
        ("deflate, gzip", gzip(&zlib(&text()))),
        ("br, zstd", zstd(BROTLI)),
    ] {
        for step in [1, 2, 3, 7, 1000] {
            let result = decode(coding, &data, step);
            assert_eq!(result.unwrap(), text(), "{coding} in steps of {step} bytes");
        }
    }
}

#[test]
fn output_larger_than_the_buffer_comes_out_whole() {
    let mut big: Vec<u8> = (0..OUT as u32 * 5).map(|i| (i % 251) as u8).collect();
    for len in [OUT - 1, OUT, OUT + 1, big.len()] {
        big.truncate(len.max(1));
        for (coding, data) in [
            ("gzip", gzip(&big)),
            ("zstd", zstd(&big)),
            ("deflate", zlib(&big)),
        ] {
            assert!(
                decode(coding, &data, 4096).unwrap() == big,
                "{coding} {len}"
            );
        }
        big = (0..OUT as u32 * 5).map(|i| (i % 251) as u8).collect();
    }
}

/// JSON that does not compress too well, so the output spans several 16 KB pieces as when read from the network.
fn orders(len: usize, seed: u64) -> Vec<u8> {
    let mut random = seed;
    let mut out = b"[".to_vec();
    while out.len() < len {
        random = next(random);
        let row = format!(
            r#"{{"id":{random},"ten":"Đơn hàng số {}"}},"#,
            random % 5000
        );
        out.extend(row.as_bytes());
    }
    out.extend(b"{}]");
    out
}

fn next(random: u64) -> u64 {
    let random = random ^ (random << 13);
    let random = random ^ (random >> 7);
    random ^ (random << 17)
}

#[test]
fn large_json_comes_out_whole() {
    for len in [66_000, 100_000, 250_000, 400_000] {
        let text = orders(len, 1);
        for (coding, data) in [
            ("gzip", gzip(&text)),
            ("deflate", zlib(&text)),
            ("deflate", raw_deflate(&text)),
            ("zstd", zstd(&text)),
            ("deflate, gzip", gzip(&zlib(&text))),
        ] {
            let result = decode(coding, &data, 16 * 1024);
            assert!(result == Ok(text.clone()), "{coding} {len}");
        }
    }
    let text = decode("br", BROTLI_JSON, 16 * 1024).unwrap();
    assert_eq!(text.len(), 101_895);
    let rows: serde_json::Value = serde_json::from_slice(&text).unwrap();
    assert_eq!(rows.as_array().unwrap().len(), 1500);
}

#[test]
fn random_bodies_survive_random_chunks() {
    let mut random = 20;
    for round in 0..200 {
        let mut below = |limit: u64| {
            random = next(random);
            (random % limit) as usize
        };
        let len = [below(200), below(70_000), below(400_000)][below(3)];
        let mut text = match below(3) {
            0 => orders(len, round + 1),
            1 => vec![7; len],
            _ => (0..len).map(|_| below(256) as u8).collect(),
        };
        text.truncate(len);
        let step =
            [4096, 16 * 1024, 1 + below(100_000)][below(3)].min(1 + below(len as u64 + 1) * 8);
        let step = step.max(1 + len / 300);
        for (coding, data) in [
            ("gzip", gzip(&text)),
            ("deflate", zlib(&text)),
            ("deflate", raw_deflate(&text)),
            ("zstd", zstd(&text)),
        ] {
            let result = decode(coding, &data, step);
            assert!(
                result.as_ref() == Ok(&text),
                "round {round}: {coding}, {len} bytes, in steps of {step} bytes"
            );
        }
    }
}

#[test]
fn gzip_header_fields_members_and_trailing_junk() {
    let mut named = GzBuilder::new()
        .filename("tên.txt")
        .comment("ghi chú")
        .extra(vec![1, 2, 3])
        .write(vec![], Compression::fast());
    named.write_all(b"one ").unwrap();
    let mut data = named.finish().unwrap();
    data.extend(gzip(b"two"));
    for step in [1, 5, 500] {
        assert_eq!(decode("gzip", &data, step).unwrap(), b"one two");
    }
    data.extend(b"rac o cuoi");
    assert_eq!(decode("gzip", &data, 3).unwrap(), b"one two");
}

#[test]
fn corrupt_and_truncated_data_is_reported() {
    let flip = |mut data: Vec<u8>, at: usize| {
        let at = data.len() - at;
        data[at] ^= 0xff;
        data
    };
    assert_eq!(
        decode("gzip", b"not gzip", 8).unwrap_err(),
        "the content is not gzip"
    );
    assert!(
        decode("gzip", &flip(gzip(&text()), 6), 9)
            .unwrap_err()
            .contains("wrong checksum")
    );
    assert!(decode("br", b"\xff\xff\xff\xff", 9).is_err());
    assert!(decode("zstd", b"not zstd", 9).is_err());
    assert!(decode("deflate", b"not deflate at all", 9).is_err());
    for (coding, data) in [
        ("gzip", gzip(&text())),
        ("deflate", zlib(&text())),
        ("br", BROTLI.to_vec()),
        ("zstd", zstd(&text())),
    ] {
        for cut in [1, 5, data.len() - 1] {
            let error = decode(coding, &data[..cut], 4).unwrap_err();
            assert!(error.contains("is cut off"), "{coding} {cut}: {error}");
        }
        assert_eq!(
            decode(coding, b"", 1).unwrap(),
            b"",
            "an empty body is not an error"
        );
    }
}

#[test]
fn unknown_coding_and_plain_bodies() {
    let of =
        |value: &str| Decoder::for_headers(&[("content-encoding", value)].into_iter().collect());
    assert!(of("weird").err().unwrap().contains("weird"));
    assert!(of("identity").unwrap().is_none());
    assert!(of("").unwrap().is_none());
    let chunked = [("Transfer-Encoding", "chunked")].into_iter().collect();
    assert!(Decoder::for_headers(&chunked).unwrap().is_none());
}

/// A decompression bomb must stop as soon as the receiver refuses, not expand fully and then check.
#[test]
fn bomb_stops_as_soon_as_the_receiver_refuses() {
    let headers = [("Content-Encoding", "br")].into_iter().collect();
    let mut decoder = Decoder::for_headers(&headers).unwrap().unwrap();
    let mut seen = 0;
    let result = decoder.push(BROTLI_BOMB, &mut |piece| {
        seen += piece.len();
        if seen > 1_000_000 {
            return Err(HttpError::BodyTooLarge { limit: 1_000_000 });
        }
        Ok(())
    });
    assert!(matches!(
        result,
        Err(DecodeFail::Stopped(HttpError::BodyTooLarge { .. }))
    ));
    assert!(seen <= 1_000_000 + OUT, "{seen}");
}
