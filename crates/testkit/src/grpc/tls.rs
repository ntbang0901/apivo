//! CA, server certificate and client certificate generated at run time.

use openssl::{
    asn1::Asn1Time,
    bn::{BigNum, MsbOption},
    ec::{EcGroup, EcKey},
    hash::MessageDigest,
    nid::Nid,
    pkey::{PKey, Private},
    ssl::{AlpnError, Ssl, SslAcceptor, SslMethod, SslVerifyMode, select_next_proto},
    x509::{
        X509, X509NameBuilder,
        extension::{BasicConstraints, SubjectAlternativeName},
    },
};
use tokio::io::AsyncReadExt;
use tokio_openssl::SslStream;

use super::Tcp;

/// Name written in the server certificate, besides `127.0.0.1` and `localhost`.
const SERVER_NAME: &str = "shop.test";

pub struct GrpcCertificates {
    ca: X509,
    server: (X509, PKey<Private>),
    client: (X509, PKey<Private>),
}

impl GrpcCertificates {
    pub(super) fn generate() -> Self {
        let ca_key = key();
        let ca = certificate("Test CA", &ca_key, None);
        let issue = |name: &str| {
            let own = key();
            let cert = certificate(name, &own, Some((&ca, &ca_key)));
            (cert, own)
        };
        let server = issue(SERVER_NAME);
        let client = issue("Test client");
        Self { ca, server, client }
    }

    pub fn ca_pem(&self) -> Vec<u8> {
        self.ca.to_pem().expect("write PEM")
    }

    pub fn client_pem(&self) -> Vec<u8> {
        self.client.0.to_pem().expect("write PEM")
    }

    pub fn client_key_pem(&self) -> Vec<u8> {
        self.client.1.private_key_to_pem_pkcs8().expect("write PEM")
    }

    pub(super) fn acceptor(&self, client_certificate: bool) -> SslAcceptor {
        let mut builder =
            SslAcceptor::mozilla_intermediate_v5(SslMethod::tls_server()).expect("set up TLS");
        builder
            .set_certificate(&self.server.0)
            .expect("certificate");
        builder.set_private_key(&self.server.1).expect("key");
        builder.set_alpn_select_callback(|_, offered| {
            select_next_proto(b"\x02h2", offered).ok_or(AlpnError::NOACK)
        });
        if client_certificate {
            let store = builder.cert_store_mut();
            store.add_cert(self.ca.clone()).expect("add the CA");
            builder.set_verify(SslVerifyMode::PEER | SslVerifyMode::FAIL_IF_NO_PEER_CERT);
        }
        builder.build()
    }
}

pub(super) async fn accept(acceptor: &SslAcceptor, stream: Tcp) -> Option<SslStream<Tcp>> {
    let ssl = Ssl::new(acceptor.context()).ok()?;
    let mut stream = SslStream::new(ssl, stream).ok()?;
    if std::pin::Pin::new(&mut stream).accept().await.is_err() {
        // Closing with unread bytes makes TCP send RST, which can lose the TLS alert just sent.
        let mut left = [0; 1024];
        let drain = async { while matches!(stream.get_mut().read(&mut left).await, Ok(1..)) {} };
        let _ = tokio::time::timeout(std::time::Duration::from_secs(1), drain).await;
        return None;
    }
    Some(stream)
}

fn key() -> PKey<Private> {
    let group = EcGroup::from_curve_name(Nid::X9_62_PRIME256V1).expect("curve");
    let key = EcKey::generate(&group).expect("generate a key");
    PKey::from_ec_key(key).expect("wrap the key")
}

/// Without an issuer this is a self-signed CA.
fn certificate(name: &str, own: &PKey<Private>, issuer: Option<(&X509, &PKey<Private>)>) -> X509 {
    let mut subject = X509NameBuilder::new().expect("name");
    subject.append_entry_by_text("CN", name).expect("CN");
    let subject = subject.build();
    let mut serial = BigNum::new().expect("number");
    serial.rand(100, MsbOption::ONE, false).expect("random");
    let mut builder = X509::builder().expect("certificate");
    builder.set_version(2).expect("version");
    let serial = serial.to_asn1_integer().expect("serial number");
    builder.set_serial_number(&serial).expect("serial number");
    builder.set_subject_name(&subject).expect("name");
    let issued_by = issuer.map_or(&*subject, |(ca, _)| ca.subject_name());
    builder.set_issuer_name(issued_by).expect("issuer");
    let from = Asn1Time::days_from_now(0).expect("date");
    builder.set_not_before(&from).expect("date");
    let to = Asn1Time::days_from_now(30).expect("date");
    builder.set_not_after(&to).expect("date");
    builder.set_pubkey(own).expect("key");
    if issuer.is_none() {
        let ca = BasicConstraints::new().critical().ca().build().expect("CA");
        builder.append_extension(ca).expect("CA");
    } else if name == SERVER_NAME {
        let names = SubjectAlternativeName::new()
            .dns(SERVER_NAME)
            .dns("localhost")
            .ip("127.0.0.1")
            .build(&builder.x509v3_context(None, None))
            .expect("alternative names");
        builder.append_extension(names).expect("alternative names");
    }
    let signer = issuer.map_or(own, |(_, ca_key)| ca_key);
    builder
        .sign(signer, MessageDigest::sha256())
        .expect("sign the certificate");
    builder.build()
}
