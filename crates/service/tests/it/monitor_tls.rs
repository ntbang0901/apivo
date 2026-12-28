//! A monitor meeting a self-signed server: turn verification off for it, or trust the CA set in the
//! app.

use std::{
    io::{Read as _, Write as _},
    net::TcpListener,
    path::Path,
    thread,
};

use openssl::{
    asn1::Asn1Time,
    hash::MessageDigest,
    pkey::PKey,
    rsa::Rsa,
    ssl::{SslAcceptor, SslMethod},
    x509::{X509, X509NameBuilder, extension::SubjectAlternativeName},
};
use s1post_local::now;
use serde_json::{Value, json};

use crate::support::{Bench, request};

const MINUTE: i64 = 60_000;

/// Answers `200` to every request behind a self-signed certificate written to `pem`.
fn tls_server(pem: &Path) -> String {
    let key = PKey::from_rsa(Rsa::generate(2048).unwrap()).unwrap();
    let mut name = X509NameBuilder::new().unwrap();
    name.append_entry_by_text("CN", "127.0.0.1").unwrap();
    let name = name.build();
    let mut cert = X509::builder().unwrap();
    cert.set_version(2).unwrap();
    cert.set_subject_name(&name).unwrap();
    cert.set_issuer_name(&name).unwrap();
    cert.set_pubkey(&key).unwrap();
    cert.set_not_before(&Asn1Time::days_from_now(0).unwrap())
        .unwrap();
    cert.set_not_after(&Asn1Time::days_from_now(2).unwrap())
        .unwrap();
    let names = SubjectAlternativeName::new()
        .ip("127.0.0.1")
        .build(&cert.x509v3_context(None, None))
        .unwrap();
    cert.append_extension(names).unwrap();
    cert.sign(&key, MessageDigest::sha256()).unwrap();
    let cert = cert.build();
    std::fs::write(pem, cert.to_pem().unwrap()).unwrap();

    let mut acceptor = SslAcceptor::mozilla_intermediate_v5(SslMethod::tls()).unwrap();
    acceptor.set_private_key(&key).unwrap();
    acceptor.set_certificate(&cert).unwrap();
    let acceptor = acceptor.build();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let Ok(mut stream) = acceptor.accept(stream) else {
                continue;
            };
            let mut asked = [0; 4096];
            if stream.read(&mut asked).is_ok() {
                let _ = stream.write_all(
                    b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\nok",
                );
            }
        }
    });
    format!("https://{address}/don")
}

/// The outcome of one scheduled run of the monitor running this collection.
async fn scheduled(bench: &Bench, url: &str, send: Value) -> String {
    let doc = json!({ "kind": "collection", "name": "Đơn hàng" });
    let shop = bench.add(None, doc).await;
    bench.add(Some(&shop), request("Đơn", url.to_owned())).await;
    let doc = json!({
        "name": "Đêm",
        "targets": [shop],
        "schedule": { "cron": "* * * * *", "timezone": "UTC" },
        "send": send,
    });
    let saved = bench.call("monitor.save", json!({ "doc": doc })).await;
    let next = (now() / MINUTE + 1) * MINUTE + 1000;
    bench.app.tick(next).await.unwrap();
    let found = bench
        .call("monitor.points", json!({ "id": saved["id"] }))
        .await;
    found[0]["outcome"].as_str().unwrap().to_owned()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_self_signed_server_is_refused_unless_this_monitor_skips_the_check() {
    let dir = tempfile::tempdir().unwrap();
    let url = tls_server(&dir.path().join("ca.pem"));
    let bench = Bench::new().await;
    assert_eq!(scheduled(&bench, &url, json!({})).await, "error");
    let bench = Bench::new().await;
    let off = json!({ "verifyTls": false });
    assert_eq!(scheduled(&bench, &url, off).await, "passed");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_scheduled_run_trusts_the_certificate_authority_set_in_the_app() {
    let dir = tempfile::tempdir().unwrap();
    let pem = dir.path().join("ca.pem");
    let url = tls_server(&pem);
    let bench = Bench::new().await;
    let mut settings = bench.call("settings.get", json!({})).await;
    settings["caFiles"] = json!([pem.display().to_string()]);
    bench
        .call("settings.set", json!({ "settings": settings }))
        .await;
    assert_eq!(scheduled(&bench, &url, json!({})).await, "passed");
}
