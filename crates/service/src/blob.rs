use std::ops::Range;

use bytes::Bytes;

/// Content sent straight to the UI rather than through JSON: images, PDFs, downloads.
#[derive(Clone, Debug)]
pub struct Blob {
    pub mime: String,
    pub bytes: Bytes,
    /// The `Content-Security-Policy` sent with it.
    pub policy: &'static str,
}

/// The HTTP response to a request for a [`Blob`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlobReply {
    pub status: u16,
    pub headers: Vec<(&'static str, String)>,
    pub body: Bytes,
}

/// This content came from a foreign server but shares the UI's origin, so the browser must treat it
/// as a page of another origin and run no script in it.
pub(crate) const UNTRUSTED: &str =
    "sandbox; default-src * data: blob: 'unsafe-inline'; script-src 'none'";

impl Blob {
    /// `range` is the `Range` header; WebKit's audio and video players do not work without it.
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

/// `None` when not understood, then the whole content is returned. `Some(None)` when the range is
/// outside the content.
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
