use std::ops::Range;

use bytes::Bytes;

/// Một nội dung gửi thẳng cho giao diện, không qua JSON: ảnh, PDF, file tải về.
#[derive(Clone, Debug)]
pub struct Blob {
    pub mime: String,
    pub bytes: Bytes,
    /// `Content-Security-Policy` gửi kèm.
    pub policy: &'static str,
}

/// Câu trả lời HTTP cho một lần xin [`Blob`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlobReply {
    pub status: u16,
    pub headers: Vec<(&'static str, String)>,
    pub body: Bytes,
}

/// Nội dung này do server lạ gửi về mà lại nằm cùng địa chỉ với giao diện, nên trình duyệt phải coi
/// nó là trang của một nơi khác và không chạy script nào trong đó.
pub(crate) const UNTRUSTED: &str =
    "sandbox; default-src * data: blob: 'unsafe-inline'; script-src 'none'";

impl Blob {
    /// `range` là header `Range`; trình phát nhạc và phim của WebKit không chạy nếu thiếu.
    pub fn reply(&self, range: Option<&str>) -> BlobReply {
        let total = self.bytes.len();
        let mime = match self.mime.as_str() {
            "" => "application/octet-stream",
            mime => mime,
        };
        let mut headers = vec![
            ("content-type", mime.to_owned()),
            ("content-security-policy", self.policy.to_owned()),
            ("x-content-type-options", "nosniff".to_owned()),
            ("cache-control", "no-store".to_owned()),
            ("accept-ranges", "bytes".to_owned()),
        ];
        let part = range.and_then(|range| parse(range, total));
        let (status, body) = match part {
            Some(Some(part)) => {
                let place = format!("bytes {}-{}/{total}", part.start, part.end - 1);
                headers.push(("content-range", place));
                (206, self.bytes.slice(part))
            }
            Some(None) => {
                headers.push(("content-range", format!("bytes */{total}")));
                (416, Bytes::new())
            }
            None => (200, self.bytes.clone()),
        };
        BlobReply {
            status,
            headers,
            body,
        }
    }
}

/// `None` khi không hiểu, lúc đó trả cả nội dung. `Some(None)` khi đoạn xin nằm ngoài nội dung.
fn parse(range: &str, total: usize) -> Option<Option<Range<usize>>> {
    let (from, to) = range.trim().strip_prefix("bytes=")?.split_once('-')?;
    let part = match (from, to) {
        ("", count) => total.saturating_sub(count.parse().ok()?)..total,
        (from, "") => from.parse().ok()?..total,
        (from, to) => from.parse().ok()?..to.parse::<usize>().ok()?.saturating_add(1).min(total),
    };
    Some((part.start < part.end).then_some(part))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(range: Option<&str>) -> (u16, String, String) {
        let blob = Blob {
            mime: "text/html".into(),
            bytes: Bytes::from_static(b"0123456789"),
            policy: UNTRUSTED,
        };
        let reply = blob.reply(range);
        let place = reply
            .headers
            .iter()
            .find(|(name, _)| *name == "content-range");
        (
            reply.status,
            place.map(|(_, value)| value.clone()).unwrap_or_default(),
            String::from_utf8(reply.body.to_vec()).unwrap(),
        )
    }

    #[test]
    fn a_player_can_ask_for_a_part() {
        assert_eq!(reply(None), (200, String::new(), "0123456789".into()));
        assert_eq!(
            reply(Some("bytes=2-4")),
            (206, "bytes 2-4/10".into(), "234".into())
        );
        assert_eq!(
            reply(Some("bytes=8-")),
            (206, "bytes 8-9/10".into(), "89".into())
        );
        assert_eq!(
            reply(Some("bytes=-3")),
            (206, "bytes 7-9/10".into(), "789".into())
        );
        assert_eq!(
            reply(Some("bytes=5-99")),
            (206, "bytes 5-9/10".into(), "56789".into())
        );
        assert_eq!(
            reply(Some("bytes=10-")),
            (416, "bytes */10".into(), String::new())
        );
        assert_eq!(reply(Some("dong=1-2")).0, 200);
        assert_eq!(reply(Some("bytes=a-b")).0, 200);
    }

    #[test]
    fn pages_from_a_server_can_never_run_scripts_here() {
        let blob = Blob {
            mime: "text/html".into(),
            bytes: Bytes::new(),
            policy: UNTRUSTED,
        };
        let headers = blob.reply(None).headers;
        let policy = headers
            .iter()
            .find(|(name, _)| *name == "content-security-policy");
        assert!(policy.unwrap().1.starts_with("sandbox;"));
        assert!(policy.unwrap().1.contains("script-src 'none'"));
    }
}
