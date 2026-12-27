use openssl::{
    asn1::{Asn1Time, Asn1TimeRef},
    hash::MessageDigest,
    ssl::SslRef,
    x509::{X509NameRef, X509Ref},
};
use s1post_core::{CertInfo, ClientAuth, TlsInfo};

use super::asked::asked;

pub(super) fn describe(ssl: &SslRef, verify_error: Option<String>) -> TlsInfo {
    let chain = ssl.peer_cert_chain();
    TlsInfo {
        version: ssl.version_str().to_owned(),
        cipher: ssl.current_cipher().map_or("", |c| c.name()).to_owned(),
        alpn: ssl
            .selected_alpn_protocol()
            .map(|name| String::from_utf8_lossy(name).into_owned()),
        verify_error,
        certificates: chain.into_iter().flatten().map(certificate).collect(),
        client: asked(ssl).then(|| ClientAuth {
            certificate: ssl.certificate().map(|own| Box::new(certificate(own))),
        }),
    }
}

fn certificate(cert: &X509Ref) -> CertInfo {
    let serial = cert.serial_number().to_bn().and_then(|n| n.to_hex_str());
    let digest = cert.digest(MessageDigest::sha256());
    CertInfo {
        subject: name(cert.subject_name()),
        issuer: name(cert.issuer_name()),
        serial: serial.map_or_else(|_| String::new(), |s| s.to_string()),
        valid_from: seconds(cert.not_before()),
        valid_to: seconds(cert.not_after()),
        alt_names: alt_names(cert),
        sha256: digest.map_or_else(|_| String::new(), |d| hex(&d)),
    }
}

fn name(name: &X509NameRef) -> String {
    let parts: Vec<_> = name
        .entries()
        .map(|entry| {
            let key = entry.object().nid().short_name().unwrap_or("?");
            let value = entry.data().to_string().unwrap_or_default();
            format!("{key}={value}")
        })
        .collect();
    parts.join(", ")
}

pub(super) fn alt_names(cert: &X509Ref) -> Vec<String> {
    let names = cert.subject_alt_names();
    let text = |name: &openssl::x509::GeneralNameRef| {
        let plain = name.dnsname().or(name.email()).or(name.uri());
        plain.map(str::to_owned).or_else(|| {
            let bytes = name.ipaddress()?;
            <[u8; 4]>::try_from(bytes)
                .map(|b| std::net::IpAddr::from(b).to_string())
                .or_else(|_| {
                    <[u8; 16]>::try_from(bytes).map(|b| std::net::IpAddr::from(b).to_string())
                })
                .ok()
        })
    };
    names.iter().flatten().filter_map(text).collect()
}

fn seconds(time: &Asn1TimeRef) -> i64 {
    let since = Asn1Time::from_unix(0).and_then(|epoch| epoch.diff(time));
    since.map_or(0, |d| i64::from(d.days) * 86_400 + i64::from(d.secs))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
