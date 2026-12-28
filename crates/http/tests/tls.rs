//! Certificate checks, versions, cipher suites and client certificates.

mod common;

use std::{path::PathBuf, sync::Arc};

use common::{pki::*, *};
use openssl::{
    hash::MessageDigest,
    nid::Nid,
    pkcs12::Pkcs12,
    provider::Provider,
    ssl::{SslAcceptorBuilder, SslOptions, SslVerifyMode, SslVersion},
    stack::Stack,
    symm::Cipher,
    x509::store::X509StoreBuilder,
};
use s1post_http::{
    CertSource, Client, ClientCert, ClientConfig, HttpError, ResolveOverride, SendOptions,
    TlsVersion,
};

/// The test host names all point to this machine.
fn config(extra_ca: &[&Temp]) -> ClientConfig {
    let resolve = ["server.test", "other.test", "a.wild.test"].map(|host| ResolveOverride {
        host: host.into(),
        port: None,
        address: [127, 0, 0, 1].into(),
    });
    ClientConfig {
        extra_ca: extra_ca.iter().map(|f| f.0.clone()).collect(),
        resolve: resolve.into(),
        ..ClientConfig::default()
    }
}

fn unverified() -> SendOptions {
    SendOptions {
        verify_tls: false,
        ..options()
    }
}

#[tokio::test]
async fn trusted_chain_is_accepted_and_described() {
    let root = authority("s1post Root");
    let middle = issue(
        Spec {
            name: "s1post Middle",
            is_ca: true,
            ..Spec::default()
        },
        Some(&root),
    );
    let leaf = issue(Spec::default(), Some(&middle));
    let ca = file("root.pem", pem(&[&root.cert]));
    let server = tls_server(acceptor(&leaf, &[&middle.cert]), replies).await;
    let client = Client::new(config(&[&ca])).unwrap();

    for host in ["server.test", "SERVER.test", "localhost", "127.0.0.1"] {
        let exchange = send(&client, get(&server.https(host, "/"))).await;
        assert_eq!(exchange.response().body, "ok", "{host}");
    }
    let exchange = send(&client, get(&server.https("server.test", "/"))).await;
    let tls = exchange
        .last()
        .connection
        .as_ref()
        .unwrap()
        .tls
        .clone()
        .unwrap();
    assert_eq!(tls.version, "TLSv1.3");
    assert!(tls.cipher.starts_with("TLS_"), "{}", tls.cipher);
    assert_eq!(tls.verify_error, None);
    assert_eq!(tls.certificates.len(), 2);
    let shown = &tls.certificates[0];
    assert_eq!(shown.subject, "O=s1post test, CN=server.test");
    assert_eq!(shown.issuer, "O=s1post test, CN=s1post Middle");
    assert_eq!(shown.alt_names, ["server.test", "localhost", "127.0.0.1"]);
    assert_eq!(shown.valid_to - shown.valid_from, 31 * 86_400);
    let digest = leaf
        .cert
        .digest(openssl::hash::MessageDigest::sha256())
        .unwrap();
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(shown.sha256, hex);
    let serial = leaf
        .cert
        .serial_number()
        .to_bn()
        .unwrap()
        .to_hex_str()
        .unwrap();
    assert_eq!(shown.serial, serial.to_string());
}

#[tokio::test]
async fn bad_certificates_are_refused_with_the_reason() {
    let root = authority("s1post Root");
    let stranger = authority("Stranger Root");
    let ca = file("root.pem", pem(&[&root.cert]));
    let spec = Spec::default;
    let middle = Spec {
        name: "Middle",
        is_ca: true,
        ..spec()
    };
    let middle = issue(middle, Some(&stranger));
    let cases = [
        (
            "self-signed",
            "DEPTH_ZERO_SELF_SIGNED_CERT",
            "server.test",
            issue(spec(), None),
            vec![],
        ),
        (
            "expired",
            "CERT_HAS_EXPIRED",
            "server.test",
            issue(
                Spec {
                    days: (-30, -2),
                    ..spec()
                },
                Some(&root),
            ),
            vec![],
        ),
        (
            "not valid yet",
            "CERT_NOT_YET_VALID",
            "server.test",
            issue(
                Spec {
                    days: (2, 30),
                    ..spec()
                },
                Some(&root),
            ),
            vec![],
        ),
        (
            "host name mismatch",
            "ERR_TLS_CERT_ALTNAME_INVALID",
            "other.test",
            issue(spec(), Some(&root)),
            vec![],
        ),
        (
            "host name mismatch",
            "ERR_TLS_CERT_ALTNAME_INVALID",
            "127.0.0.1",
            issue(
                Spec {
                    alt: &["server.test"],
                    ..spec()
                },
                Some(&root),
            ),
            vec![],
        ),
        (
            "expired",
            "CERT_HAS_EXPIRED",
            "server.test",
            issue(
                Spec {
                    days: (-30, -2),
                    ..spec()
                },
                None,
            ),
            vec![],
        ),
        (
            "untrusted CA",
            "UNABLE_TO_VERIFY_LEAF_SIGNATURE",
            "server.test",
            issue(spec(), Some(&stranger)),
            vec![],
        ),
        (
            "untrusted CA",
            "UNABLE_TO_GET_ISSUER_CERT_LOCALLY",
            "server.test",
            issue(spec(), Some(&middle)),
            vec![middle.cert.clone()],
        ),
        (
            "untrusted CA",
            "SELF_SIGNED_CERT_IN_CHAIN",
            "server.test",
            issue(spec(), Some(&stranger)),
            vec![stranger.cert.clone()],
        ),
    ];
    for (reason, code, host, identity, chain) in cases {
        let chain: Vec<_> = chain.iter().collect();
        let server = tls_server(acceptor(&identity, &chain), replies).await;
        let client = Client::new(config(&[&ca])).unwrap();
        let url = server.https(host, "/");
        let error = fail(&client, get(&url), &options()).await;
        assert!(
            matches!(&error, HttpError::Tls { reason: r, .. } if r.contains(reason)),
            "{code}: {error}"
        );
        assert_eq!(error.code(), code);
        assert!(
            server.requests().is_empty(),
            "{code}: the request must not leave the machine"
        );

        // With verification off it can be sent, but it still has to say what is wrong with the certificate.
        let exchange = send_with(&client, get(&url), &unverified()).await.unwrap();
        let tls = exchange
            .last()
            .connection
            .as_ref()
            .unwrap()
            .tls
            .clone()
            .unwrap();
        assert!(tls.verify_error.unwrap().contains(code), "{code}");
        // An unverified connection must not be reused for a send with verification.
        let error = fail(&client, get(&url), &options()).await;
        assert_eq!(error.code(), code);
    }
}

#[tokio::test]
async fn wrong_name_message_lists_what_the_certificate_is_for() {
    let identity = issue(
        Spec {
            alt: &["a.test", "*.wild.test"],
            ..Spec::default()
        },
        None,
    );
    let ca = file("self.pem", pem(&[&identity.cert]));
    let server = tls_server(acceptor(&identity, &[]), replies).await;
    // Trusting the server's self-signed certificate directly must work too.
    let client = Client::new(config(&[&ca])).unwrap();
    send(&client, get(&server.https("a.wild.test", "/"))).await;
    let error = fail(&client, get(&server.https("other.test", "/")), &options()).await;
    let text = error.to_string();
    assert!(
        text.contains("a.test, *.wild.test") && text.contains("other.test"),
        "{text}"
    );
}

#[tokio::test]
async fn system_roots_are_loaded_and_do_not_trust_strangers() {
    // There is no network to try a real site, so only check that the macOS CA store loads and that an
    // unknown certificate is rejected.
    let server = tls_server(acceptor(&issue(Spec::default(), None), &[]), replies).await;
    let error = fail(&client(), get(&server.https("localhost", "/")), &options()).await;
    assert_eq!(error.code(), "DEPTH_ZERO_SELF_SIGNED_CERT");
}

fn only(mut acceptor: SslAcceptorBuilder, version: SslVersion) -> SslAcceptorBuilder {
    acceptor.clear_options(SslOptions::NO_TLSV1 | SslOptions::NO_TLSV1_1);
    acceptor.set_security_level(0);
    acceptor.set_min_proto_version(Some(version)).unwrap();
    acceptor.set_max_proto_version(Some(version)).unwrap();
    acceptor.set_cipher_list("ALL:@SECLEVEL=0").unwrap();
    acceptor
}

#[tokio::test]
async fn versions_can_be_turned_off_one_by_one() {
    use TlsVersion::*;
    let identity = issue(
        Spec {
            key: rsa_key(2048),
            ..Spec::default()
        },
        None,
    );
    let ca = file("self.pem", pem(&[&identity.cert]));
    let client = Client::new(config(&[&ca])).unwrap();
    let all = [
        (Tls10, SslVersion::TLS1, "TLSv1"),
        (Tls11, SslVersion::TLS1_1, "TLSv1.1"),
        (Tls12, SslVersion::TLS1_2, "TLSv1.2"),
        (Tls13, SslVersion::TLS1_3, "TLSv1.3"),
    ];
    for (version, server_version, name) in all {
        let server = tls_server(only(acceptor(&identity, &[]), server_version), replies).await;
        let url = server.https("server.test", "/");
        let with = |disabled: Vec<TlsVersion>| SendOptions {
            disabled_tls: disabled,
            ..options()
        };
        let others = all.iter().map(|v| v.0).filter(|v| *v != version).collect();
        let exchange = send_with(&client, get(&url), &with(others)).await.unwrap();
        let tls = exchange
            .last()
            .connection
            .as_ref()
            .unwrap()
            .tls
            .clone()
            .unwrap();
        assert_eq!(tls.version, name);

        let error = fail(&client, get(&url), &with(vec![version])).await;
        assert!(matches!(error, HttpError::Tls { .. }), "{name}: {error:?}");
        if matches!(version, Tls10 | Tls11) {
            // The default does not lower security, and must say how to reach an old server.
            let error = fail(&client, get(&url), &options()).await;
            assert!(
                error.to_string().contains("turn off TLS 1.2 and 1.3"),
                "{name}: {error}"
            );
        }
    }
}

#[tokio::test]
async fn chosen_ciphers_are_used() {
    let identity = issue(
        Spec {
            key: rsa_key(2048),
            ..Spec::default()
        },
        None,
    );
    let ca = file("self.pem", pem(&[&identity.cert]));
    let client = Client::new(config(&[&ca])).unwrap();
    let mut builder = acceptor(&identity, &[]);
    builder.set_security_level(0);
    builder.set_cipher_list("ALL:@SECLEVEL=0").unwrap();
    let server = tls_server(builder, replies).await;
    for (cipher, version) in [
        ("ECDHE-RSA-AES256-SHA", "TLSv1.2"),
        ("ECDHE-RSA-CHACHA20-POLY1305", "TLSv1.2"),
        ("TLS_CHACHA20_POLY1305_SHA256", "TLSv1.3"),
        ("TLS_AES_128_GCM_SHA256", "TLSv1.3"),
    ] {
        let options = SendOptions {
            ciphers: vec![cipher.into()],
            ..options()
        };
        let exchange = send_with(&client, get(&server.https("server.test", "/")), &options)
            .await
            .unwrap();
        let tls = exchange
            .last()
            .connection
            .as_ref()
            .unwrap()
            .tls
            .clone()
            .unwrap();
        assert_eq!(
            (tls.cipher.as_str(), tls.version.as_str()),
            (cipher, version)
        );
    }
    let options = SendOptions {
        ciphers: vec!["NO-SUCH-CIPHER".into()],
        ..options()
    };
    let error = fail(&client, get(&server.https("server.test", "/")), &options).await;
    assert!(
        matches!(&error, HttpError::InvalidRequest(r) if r.contains("NO-SUCH-CIPHER")),
        "{error:?}"
    );
}

/// A server requiring a client certificate signed by `ca`; it returns the name in the certificate and the chain length.
async fn demanding(identity: &Cert, ca: &Cert, version: SslVersion) -> Server {
    let mut builder = acceptor(identity, &[]);
    let mut store = X509StoreBuilder::new().unwrap();
    store.add_cert(ca.cert.clone()).unwrap();
    builder.set_verify_cert_store(store.build()).unwrap();
    builder.set_verify(SslVerifyMode::PEER | SslVerifyMode::FAIL_IF_NO_PEER_CERT);
    builder.set_max_proto_version(Some(version)).unwrap();
    tls_server(builder, replies).await
}

struct Material {
    root: Cert,
    server: Cert,
    trust: Temp,
    client: Cert,
    middle: Cert,
}

fn material() -> Material {
    let root = authority("Client Root");
    let middle = issue(
        Spec {
            name: "Client Middle",
            is_ca: true,
            ..Spec::default()
        },
        Some(&root),
    );
    let client = issue(
        Spec {
            name: "me",
            alt: &[],
            key: rsa_key(2048),
            ..Spec::default()
        },
        Some(&middle),
    );
    let server = issue(Spec::default(), None);
    let trust = file("self.pem", pem(&[&server.cert]));
    Material {
        root,
        server,
        trust,
        client,
        middle,
    }
}

fn cert(source: CertSource, passphrase: Option<&str>, matches: &[&str]) -> ClientCert {
    ClientCert {
        matches: matches.iter().map(|m| m.to_string()).collect(),
        source,
        passphrase: passphrase.map(str::to_owned),
    }
}

fn pfx(material: &Material, password: &str, legacy: bool) -> Vec<u8> {
    let mut chain = Stack::new().unwrap();
    chain.push(material.middle.cert.clone()).unwrap();
    let mut builder = Pkcs12::builder();
    builder
        .name("me")
        .pkey(&material.client.key)
        .cert(&material.client.cert)
        .ca(chain);
    if legacy {
        builder.key_algorithm(Nid::PBE_WITHSHA1AND3_KEY_TRIPLEDES_CBC);
        builder.cert_algorithm(Nid::PBE_WITHSHA1AND40BITRC2_CBC);
        builder.mac_md(openssl::hash::MessageDigest::sha1());
    }
    builder.build2(password).unwrap().to_der().unwrap()
}

#[tokio::test]
async fn a_certificate_counts_only_when_the_server_asks_for_it() {
    let m = material();
    let chain = pem(&[&m.client.cert, &m.middle.cert]);
    let pair = [chain, m.client.key.private_key_to_pem_pkcs8().unwrap()].concat();
    let file = file("client.pem", &pair);
    let source = CertSource::Pem {
        cert: file.0.clone(),
        key: None,
    };
    let client = Client::new(ClientConfig {
        client_certs: vec![cert(source, None, &[])],
        ..config(&[&m.trust])
    })
    .unwrap();
    for version in [SslVersion::TLS1_2, SslVersion::TLS1_3] {
        // The server does not ask, so nothing is sent even though the app has a matching certificate.
        let mut quiet = acceptor(&m.server, &[]);
        quiet.set_max_proto_version(Some(version)).unwrap();
        let server = tls_server(quiet, replies).await;
        let exchange = send(&client, get(&server.https("server.test", "/"))).await;
        let connection = exchange.last().connection.clone().unwrap();
        assert_eq!(connection.tls.unwrap().client, None);

        // The server asks without requiring and the app has no certificate: it is recorded as asked.
        let mut asking = acceptor(&m.server, &[]);
        asking.set_verify(SslVerifyMode::PEER);
        asking.set_max_proto_version(Some(version)).unwrap();
        let server = tls_server(asking, replies).await;
        let bare = Client::new(config(&[&m.trust])).unwrap();
        let exchange = send(&bare, get(&server.https("server.test", "/"))).await;
        let connection = exchange.last().connection.clone().unwrap();
        let asked = connection.tls.unwrap().client.unwrap();
        assert_eq!(asked.certificate, None);
    }
}

#[tokio::test]
async fn client_certificates_in_every_format() {
    let m = material();
    let chain = pem(&[&m.client.cert, &m.middle.cert]);
    let plain_key = m.client.key.private_key_to_pem_pkcs8().unwrap();
    let locked_key = m
        .client
        .key
        .private_key_to_pem_pkcs8_passphrase(Cipher::aes_256_cbc(), "mật khẩu".as_bytes())
        .unwrap();
    let old_key = m
        .client
        .key
        .rsa()
        .unwrap()
        .private_key_to_pem_passphrase(Cipher::aes_128_cbc(), b"pw")
        .unwrap();
    let cert_file = file("client.pem", &chain);
    let key_file = file("client.key", &plain_key);
    let locked = file("locked.key", &locked_key);
    let old = file("old.key", &old_key);
    // Key first, intermediate before the client certificate: a common jumbled order.
    let mixed = file(
        "mixed.pem",
        [&plain_key[..], &pem(&[&m.middle.cert, &m.client.cert])].concat(),
    );
    let new_pfx = file("new.p12", pfx(&m, "pw", false));
    let empty_pfx = file("empty.p12", pfx(&m, "", false));

    let pem_source = |key: Option<&Temp>| CertSource::Pem {
        cert: cert_file.0.clone(),
        key: key.map(|k| k.0.clone()),
    };
    let single = CertSource::Pem {
        cert: mixed.0.clone(),
        key: None,
    };
    for version in [SslVersion::TLS1_2, SslVersion::TLS1_3] {
        let server = demanding(&m.server, &m.root, version).await;
        let url = server.https("server.test", "/");
        for (name, source, passphrase) in [
            ("pem", pem_source(Some(&key_file)), None),
            (
                "pem, unneeded passphrase",
                pem_source(Some(&key_file)),
                Some("x"),
            ),
            (
                "pkcs8 with passphrase",
                pem_source(Some(&locked)),
                Some("mật khẩu"),
            ),
            (
                "old pem with passphrase",
                pem_source(Some(&old)),
                Some("pw"),
            ),
            ("one file", single.clone(), None),
            ("pfx", CertSource::Pfx(new_pfx.0.clone()), Some("pw")),
            (
                "pfx without password",
                CertSource::Pfx(empty_pfx.0.clone()),
                None,
            ),
        ] {
            let client = Client::new(ClientConfig {
                client_certs: vec![cert(source, passphrase, &[])],
                ..config(&[&m.trust])
            })
            .unwrap_or_else(|e| panic!("{name}: {e}"));
            let exchange = send(&client, get(&url)).await;
            assert_eq!(exchange.response().body, "ok", "{name}");
            let connection = exchange.last().connection.clone().unwrap();
            let used = connection.tls.unwrap().client.unwrap();
            let sent = used.certificate.unwrap();
            assert!(sent.subject.ends_with("CN=me"), "{}", sent.subject);
            assert!(sent.issuer.ends_with("CN=Client Middle"), "{}", sent.issuer);
            assert!(sent.valid_to > sent.valid_from);
        }
        // No certificate: TLS 1.3 only reports it after the handshake.
        let bare = Client::new(config(&[&m.trust])).unwrap();
        let error = fail(&bare, get(&url), &options()).await;
        assert!(
            matches!(&error, HttpError::Tls { reason, .. } if reason.contains("client certificate")),
            "{error:?}"
        );
    }
}

/// A separate test binary would be safer, but the provider loads for the whole process; here it only
/// matters that old PFX files can be read.
#[tokio::test]
async fn legacy_pfx_is_readable() {
    let m = material();
    let bytes = {
        let _default = Provider::try_load(None, "default", true).unwrap();
        let _legacy = Provider::try_load(None, "legacy", true).unwrap();
        pfx(&m, "pw", true)
    };
    let old_pfx = file("old.p12", bytes);
    let server = demanding(&m.server, &m.root, SslVersion::TLS1_3).await;
    let client = Client::new(ClientConfig {
        client_certs: vec![cert(CertSource::Pfx(old_pfx.0.clone()), Some("pw"), &[])],
        ..config(&[&m.trust])
    })
    .unwrap();
    send(&client, get(&server.https("server.test", "/"))).await;
}

#[test]
fn unreadable_certificate_files_fail_at_construction() {
    let m = material();
    let other_key = file("other.key", ec_key().private_key_to_pem_pkcs8().unwrap());
    let locked = file(
        "locked.key",
        m.client
            .key
            .private_key_to_pem_pkcs8_passphrase(Cipher::aes_256_cbc(), b"pw")
            .unwrap(),
    );
    let cert_file = file("client.pem", pem(&[&m.client.cert]));
    let junk = file("junk", "not a certificate");
    let p12 = file("c.p12", pfx(&m, "right", false));
    let pem_source = |cert: &Temp, key: Option<&Temp>| CertSource::Pem {
        cert: cert.0.clone(),
        key: key.map(|k| k.0.clone()),
    };
    let missing = CertSource::Pfx(PathBuf::from("/no/such.p12"));
    for (source, passphrase, reason) in [
        (pem_source(&junk, None), None, "no PEM certificate"),
        (
            pem_source(&cert_file, None),
            None,
            "no readable PEM private key",
        ),
        (
            pem_source(&cert_file, Some(&other_key)),
            None,
            "does not match",
        ),
        (
            pem_source(&cert_file, Some(&locked)),
            None,
            "no passphrase was entered",
        ),
        (
            pem_source(&cert_file, Some(&locked)),
            Some("s3cret-wrong"),
            "wrong passphrase",
        ),
        (
            CertSource::Pfx(p12.0.clone()),
            Some("s3cret-wrong"),
            "wrong passphrase",
        ),
        (
            CertSource::Pfx(p12.0.clone()),
            None,
            "no passphrase was entered",
        ),
        (CertSource::Pfx(junk.0.clone()), None, "not a PFX file"),
        (missing, None, "/no/such.p12"),
    ] {
        let config = ClientConfig {
            client_certs: vec![cert(source, passphrase, &[])],
            ..ClientConfig::default()
        };
        assert!(!format!("{:?}", config.client_certs).contains("s3cret"));
        let error = Client::new(config).err().expect(reason);
        assert!(error.to_string().contains(reason), "{reason}: {error}");
        assert!(!format!("{error:?}").contains("s3cret"));
    }
    let config = config(&[&junk]);
    assert!(
        Client::new(config).is_err(),
        "a broken extra_ca must be reported right away too"
    );
}

#[tokio::test]
async fn first_matching_client_certificate_wins() {
    let m = material();
    let source = |cert: &Cert| {
        let content = [
            cert.key.private_key_to_pem_pkcs8().unwrap(),
            pem(&[&cert.cert, &m.middle.cert]),
        ]
        .concat();
        file("identity.pem", content)
    };
    let stranger = authority("nobody");
    let (good, bad) = (source(&m.client), source(&stranger));
    let of = |file: &Temp| CertSource::Pem {
        cert: file.0.clone(),
        key: None,
    };
    let server = demanding(&m.server, &m.root, SslVersion::TLS1_2).await;
    let port = server.addr.port();
    let exact = format!("https://*.test:{port}/*");
    for (first, works) in [("https://other.example/*", true), (exact.as_str(), false)] {
        let client = Client::new(ClientConfig {
            client_certs: vec![
                cert(of(&bad), None, &[first]),
                cert(of(&good), None, &[&exact]),
            ],
            ..config(&[&m.trust])
        })
        .unwrap();
        let result = send_with(&client, get(&server.https("server.test", "/")), &options()).await;
        assert_eq!(result.is_ok(), works, "{first}: {result:?}");
    }
}

#[tokio::test]
async fn server_name_is_sent_for_names_only() {
    let identity = issue(Spec::default(), None);
    let ca = file("self.pem", pem(&[&identity.cert]));
    let mut builder = acceptor(&identity, &[]);
    let seen = Arc::new(std::sync::Mutex::new(vec![]));
    let log = seen.clone();
    builder.set_servername_callback(move |ssl, _| {
        let name = ssl
            .servername(openssl::ssl::NameType::HOST_NAME)
            .map(str::to_owned);
        log.lock().unwrap().push(name);
        Ok(())
    });
    let server = tls_server(builder, replies).await;
    let client = Client::new(config(&[&ca])).unwrap();
    for host in ["Server.test", "127.0.0.1"] {
        send(&client, get(&server.https(host, "/"))).await;
    }
    assert_eq!(
        *seen.lock().unwrap(),
        [Some("server.test".to_owned()), None]
    );
}

#[tokio::test]
async fn key_log_has_the_format_wireshark_reads() {
    let identity = issue(Spec::default(), None);
    let ca = file("self.pem", pem(&[&identity.cert]));
    let log = file("keys.log", "# cũ\n");
    let server = tls_server(acceptor(&identity, &[]), replies).await;
    let client = Client::new(ClientConfig {
        key_log: Some(log.0.clone()),
        ..config(&[&ca])
    })
    .unwrap();
    send(&client, get(&server.https("server.test", "/"))).await;
    let text = std::fs::read_to_string(&log.0).unwrap();
    assert!(
        text.starts_with("# cũ\n"),
        "the old content must not be erased"
    );
    for label in ["CLIENT_HANDSHAKE_TRAFFIC_SECRET", "SERVER_TRAFFIC_SECRET_0"] {
        let line = text.lines().find(|l| l.starts_with(label)).expect(label);
        let fields: Vec<_> = line.split(' ').collect();
        assert_eq!(fields.len(), 3);
        assert_eq!(fields[1].len(), 64, "client random");
        assert!(fields[2].bytes().all(|b| b.is_ascii_hexdigit()));
    }
}

/// A ClientHello longer than one TCP packet makes many servers and middleboxes close the connection.
#[tokio::test]
async fn greeting_fits_in_one_packet() {
    let (tell, mut told) = tokio::sync::mpsc::unbounded_channel();
    let server = server(move |mut conn| {
        let tell = tell.clone();
        async move {
            let head = conn.take(5).await.unwrap();
            tell.send(u16::from_be_bytes([head[3], head[4]])).unwrap();
        }
    })
    .await;
    let host = format!("{}.localhost", "a".repeat(60));
    let error = fail(&client(), get(&server.https(&host, "/")), &options()).await;
    // Not reaching the server yet fails with the reason instead of waiting forever.
    let len = told.try_recv().unwrap_or_else(|_| panic!("{error}"));
    assert!(len < 1000, "the ClientHello is {len} bytes");
}

#[tokio::test]
async fn plain_server_behind_https_is_explained() {
    let plain = server(|mut conn| async move {
        conn.more().await;
        conn.send("HTTP/1.1 400 Bad Request\r\n\r\n").await;
    })
    .await;
    let error = fail(&client(), get(&plain.https("localhost", "/")), &options()).await;
    assert!(error.to_string().contains("http://"), "{error}");

    let secure = tls_server(acceptor(&issue(Spec::default(), None), &[]), replies).await;
    let error = fail(&client(), get(&secure.url("/")), &options()).await;
    assert!(
        matches!(error, HttpError::Protocol(_) | HttpError::Closed),
        "{error:?}"
    );
}

#[tokio::test]
async fn body_that_ends_with_the_connection_needs_no_goodbye() {
    let identity = issue(Spec::default(), None);
    let ca = file("self.pem", pem(&[&identity.cert]));
    // The connection is dropped without close_notify, like many real servers.
    let server = tls_server(acceptor(&identity, &[]), |mut conn| async move {
        conn.request().await;
        conn.send("HTTP/1.1 200 OK\r\n\r\nto the end").await;
    })
    .await;
    let client = Client::new(config(&[&ca])).unwrap();
    let exchange = send(&client, get(&server.https("server.test", "/"))).await;
    assert_eq!(exchange.response().body, "to the end");
}

#[tokio::test]
async fn large_bodies_cross_tls_both_ways() {
    let identity = issue(Spec::default(), None);
    let ca = file("self.pem", pem(&[&identity.cert]));
    let server = tls_server(acceptor(&identity, &[]), |mut conn| async move {
        let request = conn.request().await.unwrap();
        conn.send(format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n",
            request.body.len()
        ))
        .await;
        conn.send(request.body).await;
        conn.closed().await;
    })
    .await;
    let client = Client::new(config(&[&ca])).unwrap();
    let body: Vec<u8> = (0..5_000_000u32).map(|i| (i / 3) as u8).collect();
    let exchange = send(
        &client,
        post(&server.https("server.test", "/"), body.clone()),
    )
    .await;
    assert!(exchange.response().body == body);
}

#[tokio::test]
async fn a_pinned_certificate_replaces_name_and_expiry_checks() {
    let expired = issue(
        Spec {
            name: "elsewhere.test",
            alt: &["elsewhere.test"],
            days: (-10, -1),
            ..Spec::default()
        },
        None,
    );
    let pin: [u8; 32] = (&*expired.cert.digest(MessageDigest::sha256()).unwrap())
        .try_into()
        .unwrap();
    let server = tls_server(acceptor(&expired, &[]), replies).await;
    let client = Client::new(config(&[])).unwrap();
    let pinned = |pin| SendOptions {
        pin: Some(pin),
        ..options()
    };
    let request = get(&server.https("server.test", "/"));
    let exchange = client.send(request.clone(), &pinned(pin)).await.unwrap();
    assert_eq!(exchange.response().body, "ok");

    let other = client.send(request.clone(), &pinned([7; 32])).await;
    let error = other.unwrap_err().error;
    assert!(
        matches!(error, HttpError::WrongServer { seen: Some(seen) } if seen == pin),
        "{error}"
    );
    // A correctly pinned connection is not reused for another pin, and not a byte reaches the server.
    assert_eq!(server.requests().len(), 1);
    // Without a pin it is verified as usual.
    assert!(client.send(request, &options()).await.is_err());
}
