//! Notes about things that do not break a request yet will cause trouble sooner or later.

use std::{
    collections::HashSet,
    sync::{Mutex, MutexGuard, PoisonError},
    time::{SystemTime, UNIX_EPOCH},
};

use s1post_core::{CertInfo, Hop, plural};

const HOUR: i64 = 3600;
const DAY: i64 = 24 * HOUR;
/// 90-day certificates are usually renewed with 30 days left. Under 14 days means renewal failed.
const SOON: i64 = 14 * DAY;

/// Remembers what was noted, so each is said once per run.
#[derive(Default)]
pub(crate) struct Reminders {
    told: Mutex<HashSet<String>>,
}

impl Reminders {
    /// `true` when this note has not been given yet.
    pub fn is_new(&self, text: &str) -> bool {
        self.lock().insert(text.to_owned())
    }

    fn lock(&self) -> MutexGuard<'_, HashSet<String>> {
        self.told.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn about(&self, hops: &[&Hop], now: SystemTime) -> Vec<String> {
        let now = now
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs() as i64);
        let mut told = self.lock();
        let mut texts = vec![];
        for hop in hops {
            let host = hop.request.url.host_header();
            if let Some(left) = certificate(hop).and_then(|cert| time_left(cert, now)) {
                let text = format!("the certificate of {host} {left}");
                // The remaining time shrinks during the run, so only remember the host.
                texts.extend(told.insert(host.clone()).then_some(text));
            }
            for warning in &hop.warnings {
                let text = format!("{host}{}: {warning}", hop.request.url.path);
                texts.extend(told.insert(text.clone()).then_some(text));
            }
            for cookie in &hop.refused_cookies {
                let name = match cookie.name.as_str() {
                    "" => "with no name".to_owned(),
                    name => format!("\"{name}\""),
                };
                let reason = &cookie.reason;
                let text = format!("cookie {name} from {host} was not saved: {reason}");
                texts.extend(told.insert(text.clone()).then_some(text));
            }
        }
        texts
    }
}

/// The server's own certificate.
fn certificate(hop: &Hop) -> Option<&CertInfo> {
    hop.connection.as_ref()?.tls.as_ref()?.certificates.first()
}

/// `None` while the certificate has plenty of time left.
fn time_left(cert: &CertInfo, now: i64) -> Option<String> {
    // A certificate that lives a few days needs a shorter threshold.
    let soon = SOON.min((cert.valid_to - cert.valid_from) / 3);
    match cert.valid_to - now {
        ..=0 => Some("has expired".to_owned()),
        left if left >= soon => None,
        left if left < DAY => Some(format!("expires in {}", plural(left / HOUR, "hour"))),
        left => Some(format!("expires in {}", plural(left / DAY, "day"))),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use s1post_core::{Body, Connection, Headers, HttpVersion, SentRequest, Timings, TlsInfo};
    use s1post_model::{Encoding, UrlDef};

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
            (cert(76, 14 * DAY - 1), Some("expires in 13 days")),
            (cert(89, 5 * HOUR + 10), Some("expires in 5 hours")),
            (cert(90, 0), Some("has expired")),
            (cert(90, -DAY), Some("has expired")),
            // A 6-day certificate with 3 days left is normal.
            (cert(3, 3 * DAY), None),
            (cert(5, DAY), Some("expires in 1 day")),
        ] {
            assert_eq!(time_left(&cert, NOW).as_deref(), expected, "{cert:?}");
        }
    }

    fn hop(url: &str, cert: CertInfo) -> Hop {
        let zero = Duration::ZERO;
        Hop {
            request: SentRequest {
                method: "GET".into(),
                url: UrlDef::parse(url).to_wire(Encoding::Standard).unwrap(),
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
                mock: None,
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
                    client: None,
                }),
            }),
            refused_cookies: vec![],
            warnings: vec![],
        }
    }

    #[test]
    fn a_repeated_warning_is_shown_once_and_without_the_query() {
        let reminders = Reminders::default();
        let hop = Hop {
            warnings: vec!["body thiếu đuôi".into()],
            ..hop("https://a.test/x?token=s3cret", cert(1, 89 * DAY))
        };
        assert_eq!(
            reminders.about(&[&hop, &hop], UNIX_EPOCH),
            ["a.test/x: body thiếu đuôi"]
        );
    }

    #[test]
    fn each_host_is_mentioned_once() {
        let reminders = Reminders::default();
        let now = UNIX_EPOCH + Duration::from_secs(NOW as u64);
        let hops = [
            hop("https://a.test/x", cert(80, 2 * DAY)),
            hop("https://b.test", cert(1, 89 * DAY)),
            hop("https://a.test/y", cert(80, 2 * DAY)),
            hop("https://a.test:8443", cert(80, 3 * DAY)),
        ];
        let hops: Vec<_> = hops.iter().collect();
        assert_eq!(
            reminders.about(&hops, now),
            [
                "the certificate of a.test expires in 2 days",
                "the certificate of a.test:8443 expires in 3 days"
            ]
        );
        assert!(reminders.about(&hops, now).is_empty());
    }
}
