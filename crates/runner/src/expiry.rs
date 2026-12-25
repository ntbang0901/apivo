//! Nhắc khi chứng chỉ TLS của server sắp hết hạn.

use std::{
    collections::HashSet,
    sync::{Mutex, PoisonError},
    time::{SystemTime, UNIX_EPOCH},
};

use s1post_core::{CertInfo, Hop};

const HOUR: i64 = 3600;
const DAY: i64 = 24 * HOUR;
/// Chứng chỉ 90 ngày thường được gia hạn khi còn 30 ngày. Còn dưới 14 ngày là việc đó đã hỏng.
const SOON: i64 = 14 * DAY;

/// Nhớ những host đã nhắc, để mỗi lần chạy chỉ nhắc một lần.
#[derive(Default)]
pub(crate) struct ExpiryWatch {
    told: Mutex<HashSet<String>>,
}

impl ExpiryWatch {
    pub fn check<'a>(&self, hops: impl Iterator<Item = &'a Hop>, now: SystemTime) -> Vec<String> {
        let now = now
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs() as i64);
        let mut told = self.told.lock().unwrap_or_else(PoisonError::into_inner);
        hops.filter_map(|hop| {
            let tls = hop.connection.as_ref()?.tls.as_ref()?;
            let left = time_left(tls.certificates.first()?, now)?;
            let host = hop.request.url.host_header();
            let text = format!("chứng chỉ của {host} {left}");
            told.insert(host).then_some(text)
        })
        .collect()
    }
}

/// `None` khi chứng chỉ còn hạn dài.
fn time_left(cert: &CertInfo, now: i64) -> Option<String> {
    // Chứng chỉ chỉ sống vài ngày thì mốc nhắc phải ngắn theo.
    let soon = SOON.min((cert.valid_to - cert.valid_from) / 3);
    match cert.valid_to - now {
        ..=0 => Some("đã hết hạn".to_owned()),
        left if left >= soon => None,
        left if left < DAY => Some(format!("sẽ hết hạn sau {} giờ", left / HOUR)),
        left => Some(format!("sẽ hết hạn sau {} ngày", left / DAY)),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use s1post_core::{Body, Connection, Headers, HttpVersion, SentRequest, Timings, TlsInfo};
    use s1post_model::UrlDef;

    use super::*;

    const NOW: i64 = 1_800_000_000;

    fn cert(from_days: i64, to: i64) -> CertInfo {
        CertInfo {
            subject: String::new(),
            issuer: String::new(),
            serial: String::new(),
            valid_from: NOW - from_days * DAY,
            valid_to: NOW + to,
            alt_names: vec![],
            sha256: String::new(),
        }
    }

    #[test]
    fn only_a_certificate_near_its_end_is_mentioned() {
        for (cert, expected) in [
            (cert(60, 30 * DAY), None),
            (cert(76, 14 * DAY), None),
            (cert(76, 14 * DAY - 1), Some("sẽ hết hạn sau 13 ngày")),
            (cert(89, 5 * HOUR + 10), Some("sẽ hết hạn sau 5 giờ")),
            (cert(90, 0), Some("đã hết hạn")),
            (cert(90, -DAY), Some("đã hết hạn")),
            // Chứng chỉ 6 ngày còn 3 ngày là bình thường.
            (cert(3, 3 * DAY), None),
            (cert(5, DAY), Some("sẽ hết hạn sau 1 ngày")),
        ] {
            assert_eq!(time_left(&cert, NOW).as_deref(), expected, "{cert:?}");
        }
    }

    fn hop(url: &str, cert: CertInfo) -> Hop {
        let zero = Duration::ZERO;
        Hop {
            request: SentRequest {
                method: "GET".into(),
                url: UrlDef::parse(url).to_wire(true).unwrap(),
                version: HttpVersion::Http11,
                headers: Headers::new(),
                body: Body::empty(),
                header_bytes: 0,
                body_bytes: 0,
            },
            response: None,
            timings: Timings {
                started_at: UNIX_EPOCH,
                dns: None,
                tcp: None,
                tls: None,
                send: zero,
                wait: zero,
                download: zero,
                total: zero,
            },
            connection: Some(Connection {
                local: None,
                remote: None,
                reused: false,
                proxy: None,
                tls: Some(TlsInfo {
                    version: String::new(),
                    cipher: String::new(),
                    alpn: None,
                    verify_error: None,
                    certificates: vec![cert],
                }),
            }),
        }
    }

    #[test]
    fn each_host_is_mentioned_once() {
        let watch = ExpiryWatch::default();
        let now = UNIX_EPOCH + Duration::from_secs(NOW as u64);
        let hops = [
            hop("https://a.test/x", cert(80, 2 * DAY)),
            hop("https://b.test", cert(1, 89 * DAY)),
            hop("https://a.test/y", cert(80, 2 * DAY)),
            hop("https://a.test:8443", cert(80, 3 * DAY)),
        ];
        assert_eq!(
            watch.check(hops.iter(), now),
            [
                "chứng chỉ của a.test sẽ hết hạn sau 2 ngày",
                "chứng chỉ của a.test:8443 sẽ hết hạn sau 3 ngày"
            ]
        );
        assert!(watch.check(hops.iter(), now).is_empty());
    }
}
