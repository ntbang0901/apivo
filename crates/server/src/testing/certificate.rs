//! A certificate authority made on the spot, for tests of what happens with a certificate the
//! machine trusts.

use std::{fs, path::PathBuf};

use openssl::{
    asn1::Asn1Time,
    ec::{EcGroup, EcKey},
    hash::MessageDigest,
    nid::Nid,
    pkey::{PKey, Private},
    x509::{
        X509, X509Builder, X509Name,
        extension::{BasicConstraints, ExtendedKeyUsage, SubjectAlternativeName},
    },
};

use super::TestServer;
use crate::config::TlsMode;

/// An authority with one certificate for 127.0.0.1. Its files are removed when dropped.
pub struct Authority {
    dir: tempfile::TempDir,
}

impl Authority {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().expect("temporary folder");
        let (root_name, root_key) = (named("test authority"), key());
        let mut root = certificate(&root_name, &root_name, &root_key);
        let is_authority = BasicConstraints::new().critical().ca().build();
        root.append_extension(is_authority.expect("constraints"))
            .expect("constraints");
        root.sign(&root_key, MessageDigest::sha256()).expect("sign");
        let leaf_key = key();
        let mut leaf = certificate(&named("test server"), &root_name, &leaf_key);
        let names = SubjectAlternativeName::new()
            .ip("127.0.0.1")
            .build(&leaf.x509v3_context(None, None))
            .expect("names");
        leaf.append_extension(names).expect("names");
        // macOS refuses a server certificate that does not say it is one.
        let serves = ExtendedKeyUsage::new().server_auth().build();
        leaf.append_extension(serves.expect("usage"))
            .expect("usage");
        leaf.sign(&root_key, MessageDigest::sha256()).expect("sign");

        let pem = |cert: X509Builder| cert.build().to_pem().expect("pem");
        let authority = Self { dir };
        fs::write(authority.file(), pem(root)).expect("write");
        fs::write(authority.server_certificate(), pem(leaf)).expect("write");
        let private = leaf_key.private_key_to_pem_pkcs8().expect("pem");
        fs::write(authority.server_key(), private).expect("write");
        authority
    }

    /// The authority's file, to hand to whatever is to trust the certificate.
    pub fn file(&self) -> PathBuf {
        self.dir.path().join("ca.pem")
    }

    /// The certificate it issued, for 127.0.0.1.
    pub fn server_certificate(&self) -> PathBuf {
        self.dir.path().join("server.pem")
    }

    pub fn server_key(&self) -> PathBuf {
        self.dir.path().join("server.key")
    }
}

impl Default for Authority {
    fn default() -> Self {
        Self::new()
    }
}

fn key() -> PKey<Private> {
    let group = EcGroup::from_curve_name(Nid::X9_62_PRIME256V1).expect("curve");
    PKey::from_ec_key(EcKey::generate(&group).expect("key")).expect("key")
}

fn named(text: &str) -> X509Name {
    let mut name = X509Name::builder().expect("name");
    name.append_entry_by_text("CN", text).expect("name");
    name.build()
}

fn certificate(subject: &X509Name, issuer: &X509Name, public: &PKey<Private>) -> X509Builder {
    let mut cert = X509::builder().expect("certificate");
    cert.set_version(2).expect("version");
    cert.set_subject_name(subject).expect("subject");
    cert.set_issuer_name(issuer).expect("issuer");
    let (from, until) = (Asn1Time::days_from_now(0), Asn1Time::days_from_now(30));
    cert.set_not_before(&from.expect("time")).expect("time");
    cert.set_not_after(&until.expect("time")).expect("time");
    cert.set_pubkey(public).expect("public key");
    cert
}

impl TestServer {
    /// A server whose certificate, for 127.0.0.1, comes from the returned authority.
    pub async fn start_trusted() -> (Self, Authority) {
        let authority = Authority::new();
        let (cert, secret) = (authority.server_certificate(), authority.server_key());
        let server = Self::start_with(
            |config| {
                config.tls = TlsMode::Files;
                config.certificate = Some(cert);
                config.key = Some(secret);
            },
            false,
        )
        .await;
        (server, authority)
    }
}
