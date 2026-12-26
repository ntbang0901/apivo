//! CA, chứng chỉ server và chứng chỉ client sinh lúc chạy.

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

/// Tên ghi trong chứng chỉ server, ngoài `127.0.0.1` và `localhost`.
const SERVER_NAME: &str = "shop.test";

pub struct GrpcCertificates {
    ca: X509,
    server: (X509, PKey<Private>),
    client: (X509, PKey<Private>),
}

impl GrpcCertificates {
    pub(super) fn generate() -> Self {
        let ca_key = key();
        let ca = certificate("CA thử", &ca_key, None);
        let issue = |name: &str| {
            let own = key();
            let cert = certificate(name, &own, Some((&ca, &ca_key)));
            (cert, own)
        };
        let server = issue(SERVER_NAME);
        let client = issue("client thử");
        Self { ca, server, client }
    }

    pub fn ca_pem(&self) -> Vec<u8> {
        self.ca.to_pem().expect("ghi PEM")
    }

    pub fn client_pem(&self) -> Vec<u8> {
        self.client.0.to_pem().expect("ghi PEM")
    }

    pub fn client_key_pem(&self) -> Vec<u8> {
        self.client.1.private_key_to_pem_pkcs8().expect("ghi PEM")
    }

    pub(super) fn acceptor(&self, client_certificate: bool) -> SslAcceptor {
        let mut builder =
            SslAcceptor::mozilla_intermediate_v5(SslMethod::tls_server()).expect("dựng TLS");
        builder.set_certificate(&self.server.0).expect("chứng chỉ");
        builder.set_private_key(&self.server.1).expect("khóa");
        builder.set_alpn_select_callback(|_, offered| {
            select_next_proto(b"\x02h2", offered).ok_or(AlpnError::NOACK)
        });
        if client_certificate {
            let store = builder.cert_store_mut();
            store.add_cert(self.ca.clone()).expect("thêm CA");
            builder.set_verify(SslVerifyMode::PEER | SslVerifyMode::FAIL_IF_NO_PEER_CERT);
        }
        builder.build()
    }
}

pub(super) async fn accept(acceptor: &SslAcceptor, stream: Tcp) -> Option<SslStream<Tcp>> {
    let ssl = Ssl::new(acceptor.context()).ok()?;
    let mut stream = SslStream::new(ssl, stream).ok()?;
    if std::pin::Pin::new(&mut stream).accept().await.is_err() {
        // Đóng ngay khi còn byte chưa đọc thì TCP gửi RST, có thể làm client mất cảnh báo TLS vừa gửi.
        let mut left = [0; 1024];
        let drain = async { while matches!(stream.get_mut().read(&mut left).await, Ok(1..)) {} };
        let _ = tokio::time::timeout(std::time::Duration::from_secs(1), drain).await;
        return None;
    }
    Some(stream)
}

fn key() -> PKey<Private> {
    let group = EcGroup::from_curve_name(Nid::X9_62_PRIME256V1).expect("đường cong");
    let key = EcKey::generate(&group).expect("sinh khóa");
    PKey::from_ec_key(key).expect("bọc khóa")
}

/// Không có nơi cấp thì đây là CA tự ký.
fn certificate(name: &str, own: &PKey<Private>, issuer: Option<(&X509, &PKey<Private>)>) -> X509 {
    let mut subject = X509NameBuilder::new().expect("tên");
    subject.append_entry_by_text("CN", name).expect("CN");
    let subject = subject.build();
    let mut serial = BigNum::new().expect("số");
    serial.rand(100, MsbOption::ONE, false).expect("ngẫu nhiên");
    let mut builder = X509::builder().expect("chứng chỉ");
    builder.set_version(2).expect("phiên bản");
    let serial = serial.to_asn1_integer().expect("số sê-ri");
    builder.set_serial_number(&serial).expect("số sê-ri");
    builder.set_subject_name(&subject).expect("tên");
    let issued_by = issuer.map_or(&*subject, |(ca, _)| ca.subject_name());
    builder.set_issuer_name(issued_by).expect("nơi cấp");
    let from = Asn1Time::days_from_now(0).expect("ngày");
    builder.set_not_before(&from).expect("ngày");
    let to = Asn1Time::days_from_now(30).expect("ngày");
    builder.set_not_after(&to).expect("ngày");
    builder.set_pubkey(own).expect("khóa");
    if issuer.is_none() {
        let ca = BasicConstraints::new().critical().ca().build().expect("CA");
        builder.append_extension(ca).expect("CA");
    } else if name == SERVER_NAME {
        let names = SubjectAlternativeName::new()
            .dns(SERVER_NAME)
            .dns("localhost")
            .ip("127.0.0.1")
            .build(&builder.x509v3_context(None, None))
            .expect("tên khác");
        builder.append_extension(names).expect("tên khác");
    }
    let signer = issuer.map_or(own, |(_, ca_key)| ca_key);
    builder
        .sign(signer, MessageDigest::sha256())
        .expect("ký chứng chỉ");
    builder.build()
}
