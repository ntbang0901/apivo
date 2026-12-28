//! The server certificate and what looks suspicious about it.

use std::net::IpAddr;

use s1post_core::CertInfo;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

const DAY: i64 = 24 * 3600;
const SOON: i64 = 30 * DAY;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct CertificateView {
    pub subject: String,
    pub issuer: String,
    pub serial: String,
    /// Unix milliseconds.
    pub valid_from: i64,
    pub valid_to: i64,
    pub alt_names: Vec<String>,
    pub sha256: String,
    /// As of receiving the response.
    pub problems: Vec<CertificateProblem>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum CertificateProblem {
    SelfSigned,
    Expired,
    NotYetValid,
    /// Under 30 days left.
    ExpiresSoon,
    /// Not issued for the address being sent to.
    WrongHost,
}

/// The certificate chain, the server's first. `now` in Unix seconds.
pub(super) fn chain(certificates: &[CertInfo], host: &str, now: i64) -> Vec<CertificateView> {
    let view = |(index, cert): (usize, &CertInfo)| CertificateView {
        subject: cert.subject.clone(),
        issuer: cert.issuer.clone(),
        serial: cert.serial.clone(),
        valid_from: cert.valid_from * 1000,
        valid_to: cert.valid_to * 1000,
        alt_names: cert.alt_names.clone(),
        sha256: cert.sha256.clone(),
        problems: problems(cert, (index == 0).then_some(host), now),
    };
    certificates.iter().enumerate().map(view).collect()
}

/// The client certificate sent: there is no domain to compare, but self-signed is still worth
/// saying.
pub(super) fn own(cert: &CertInfo, now: i64) -> CertificateView {
    let mut view = chain(std::slice::from_ref(cert), "", now).remove(0);
    view.problems
        .retain(|problem| *problem != CertificateProblem::WrongHost);
    view
}

/// `host` only for the server's own certificate: every root CA is self-signed and carries no
/// domain.
fn problems(cert: &CertInfo, host: Option<&str>, now: i64) -> Vec<CertificateProblem> {
    use CertificateProblem as P;
    let mut found = vec![];
    if let Some(host) = host {
        if cert.subject == cert.issuer {
            found.push(P::SelfSigned);
        }
        if !cert.alt_names.iter().any(|name| covers(name, host)) {
            found.push(P::WrongHost);
        }
    }
    if cert.valid_from > now {
        found.push(P::NotYetValid);
    }
    if cert.valid_to <= now {
        found.push(P::Expired);
    } else if cert.valid_to - now < SOON {
        found.push(P::ExpiresSoon);
    }
    found
}

fn covers(name: &str, host: &str) -> bool {
    let host = host.trim_matches(['[', ']']).trim_end_matches('.');
    if let Ok(host) = host.parse::<IpAddr>() {
        return name.parse() == Ok(host);
    }
    match name.strip_prefix("*.") {
        // A star replaces exactly one label.
        Some(parent) => host
            .split_once('.')
            .is_some_and(|(_, rest)| rest.eq_ignore_ascii_case(parent)),
        None => name.eq_ignore_ascii_case(host),
    }
}

#[cfg(test)]
mod tests {
    use super::{CertificateProblem as P, *};

    const NOW: i64 = 1_800_000_000;

    fn cert(issuer: &str, from: i64, to: i64, names: &[&str]) -> CertInfo {
        CertInfo {
            subject: "CN=a.vn".into(),
            issuer: issuer.into(),
            serial: String::new(),
            valid_from: NOW + from * DAY,
            valid_to: NOW + to * DAY,
            alt_names: names.iter().map(|name| (*name).into()).collect(),
            sha256: String::new(),
        }
    }

    #[test]
    fn a_server_certificate_is_checked_for_everything() {
        for (cert, expected) in [
            (cert("CN=CA", -60, 40, &["a.vn"]), vec![]),
            (cert("CN=a.vn", -60, 40, &["a.vn"]), vec![P::SelfSigned]),
            (cert("CN=CA", -90, 0, &["a.vn"]), vec![P::Expired]),
            (cert("CN=CA", 1, 90, &["a.vn"]), vec![P::NotYetValid]),
            (cert("CN=CA", -300, 29, &["a.vn"]), vec![P::ExpiresSoon]),
            (cert("CN=CA", -3, 3, &["a.vn"]), vec![P::ExpiresSoon]),
            (cert("CN=CA", -300, 30, &["a.vn"]), vec![]),
            (cert("CN=CA", -60, 40, &["b.vn"]), vec![P::WrongHost]),
            (cert("CN=CA", -60, 40, &[]), vec![P::WrongHost]),
        ] {
            assert_eq!(problems(&cert, Some("a.vn"), NOW), expected, "{cert:?}");
        }
    }

    #[test]
    fn a_client_certificate_is_checked_without_a_host_name() {
        let cert = cert("CN=a.vn", -90, -1, &[]);
        assert_eq!(own(&cert, NOW).problems, [P::SelfSigned, P::Expired]);
    }

    #[test]
    fn a_root_may_sign_itself() {
        let root = cert("CN=a.vn", -900, 900, &[]);
        assert!(problems(&root, None, NOW).is_empty());
    }

    #[test]
    fn a_star_stands_for_one_label() {
        for (name, host, expected) in [
            ("*.a.vn", "x.a.vn", true),
            ("*.a.vn", "a.vn", false),
            ("*.a.vn", "y.x.a.vn", false),
            ("A.vn", "a.VN", true),
            ("127.0.0.1", "127.0.0.1", true),
            ("::1", "[::1]", true),
            ("*.0.0.1", "127.0.0.1", false),
        ] {
            assert_eq!(covers(name, host), expected, "{name} {host}");
        }
    }
}
