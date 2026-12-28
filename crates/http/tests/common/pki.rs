//! Certificates and TLS servers generated at run time.

use std::{future::Future, path::PathBuf, pin::Pin, sync::Arc};

use openssl::{
    asn1::Asn1Time,
    bn::{BigNum, MsbOption},
    ec::{EcGroup, EcKey},
    hash::MessageDigest,
    nid::Nid,
    pkey::{PKey, Private},
    rsa::Rsa,
    ssl::{SslAcceptor, SslAcceptorBuilder, SslMethod},
    x509::{
        X509, X509Builder, X509NameBuilder,
        extension::{BasicConstraints, SubjectAlternativeName},
    },
};
use tokio_openssl::SslStream;

use super::{Conn, Io, Server, temp_path, wrapped};

#[derive(Clone)]
pub struct Cert {
    pub cert: X509,
    pub key: PKey<Private>,
}

pub fn ec_key() -> PKey<Private> {
    let group = EcGroup::from_curve_name(Nid::X9_62_PRIME256V1).unwrap();
    PKey::from_ec_key(EcKey::generate(&group).unwrap()).unwrap()
}

pub fn rsa_key(bits: u32) -> PKey<Private> {
    PKey::from_rsa(Rsa::generate(bits).unwrap()).unwrap()
}

pub struct Spec<'a> {
    pub name: &'a str,
    pub alt: &'a [&'a str],
    /// Validity, in days relative to today.
    pub days: (i64, i64),
    pub key: PKey<Private>,
    pub is_ca: bool,
}

impl Default for Spec<'_> {
    fn default() -> Self {
        Self {
            name: "server.test",
            alt: &["server.test", "localhost", "127.0.0.1"],
            days: (-1, 30),
            key: ec_key(),
            is_ca: false,
        }
    }
}

/// Without an issuer the certificate is self-signed.
pub fn issue(spec: Spec<'_>, issuer: Option<&Cert>) -> Cert {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let day = |days: i64| Asn1Time::from_unix(now + days * 86_400).unwrap();
    let mut name = X509NameBuilder::new().unwrap();
    name.append_entry_by_text("O", "s1post test").unwrap();
    name.append_entry_by_text("CN", spec.name).unwrap();
    let name = name.build();
    let mut serial = BigNum::new().unwrap();
    serial.rand(100, MsbOption::ONE, false).unwrap();

    let mut builder = X509Builder::new().unwrap();
    builder.set_version(2).unwrap();
    builder
        .set_serial_number(&serial.to_asn1_integer().unwrap())
        .unwrap();
    builder.set_subject_name(&name).unwrap();
    let issuer_name = issuer.map_or(&*name, |i| i.cert.subject_name());
    builder.set_issuer_name(issuer_name).unwrap();
    builder.set_not_before(&day(spec.days.0)).unwrap();
    builder.set_not_after(&day(spec.days.1)).unwrap();
    builder.set_pubkey(&spec.key).unwrap();
    if spec.is_ca {
        let ca = BasicConstraints::new().critical().ca().build().unwrap();
        builder.append_extension(ca).unwrap();
    } else if !spec.alt.is_empty() {
        let mut names = SubjectAlternativeName::new();
        for alt in spec.alt {
            match alt.parse::<std::net::IpAddr>() {
                Ok(_) => names.ip(alt),
                Err(_) => names.dns(alt),
            };
        }
        let context = builder.x509v3_context(None, None);
        let names = names.build(&context).unwrap();
        builder.append_extension(names).unwrap();
    }
    let signer = issuer.map_or(&spec.key, |i| &i.key);
    builder.sign(signer, MessageDigest::sha256()).unwrap();
    Cert {
        cert: builder.build(),
        key: spec.key,
    }
}

pub fn authority(name: &str) -> Cert {
    let spec = Spec {
        name,
        is_ca: true,
        ..Spec::default()
    };
    issue(spec, None)
}

/// A temporary file, deleted when done.
pub struct Temp(pub PathBuf);

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

pub fn file(name: &str, content: impl AsRef<[u8]>) -> Temp {
    let path = temp_path(name);
    std::fs::write(&path, content).unwrap();
    Temp(path)
}

pub fn pem(certs: &[&X509]) -> Vec<u8> {
    certs.iter().flat_map(|c| c.to_pem().unwrap()).collect()
}

pub fn acceptor(identity: &Cert, chain: &[&X509]) -> SslAcceptorBuilder {
    let mut builder = SslAcceptor::mozilla_intermediate_v5(SslMethod::tls_server()).unwrap();
    builder.set_certificate(&identity.cert).unwrap();
    builder.set_private_key(&identity.key).unwrap();
    for cert in chain {
        builder.add_extra_chain_cert(X509::clone(cert)).unwrap();
    }
    builder
}

/// A TLS server on 127.0.0.1. A failed handshake closes the connection and waits for the next one.
pub async fn tls_server<F, Fut>(acceptor: SslAcceptorBuilder, handler: F) -> Server
where
    F: Fn(Conn) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = ()> + Send + 'static,
{
    let acceptor = Arc::new(acceptor.build());
    let wrap = move |io| {
        let acceptor = acceptor.clone();
        async move {
            let ssl = openssl::ssl::Ssl::new(acceptor.context()).unwrap();
            let mut stream = SslStream::new(ssl, io).unwrap();
            Pin::new(&mut stream).accept().await.ok()?;
            Some(Box::new(stream) as Box<dyn Io>)
        }
    };
    wrapped("127.0.0.1:0", wrap, handler).await
}

pub async fn replies(mut conn: Conn) {
    while conn.request().await.is_some() {
        conn.send(super::OK).await;
    }
}
