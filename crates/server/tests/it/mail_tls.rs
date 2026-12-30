//! Reset mails over an encrypted connection to the mail server, with a password to sign in there.

use std::{fs, path::PathBuf, time::Duration};

use apivo_server::{
    config::{Mail, Security},
    testing::{Authority, TestServer},
};
use serde_json::json;

use crate::{
    inbox::{Inbox, Speaks},
    support::confirmed,
};

const PASSWORD: &str = "made-up words for a mail server";

/// A server set to send through `port`, asked for a reset link for its owner's address.
async fn asked(port: u16, security: Security, ca: Option<PathBuf>) -> TestServer {
    let dir = tempfile::tempdir().unwrap();
    let password = dir.path().join("smtp");
    fs::write(&password, format!("{PASSWORD}\n")).unwrap();
    let server = TestServer::start_with(
        |config| {
            config.mail = Some(Mail {
                host: "127.0.0.1".into(),
                port,
                security,
                user: Some("apivo".into()),
                password_file: Some(password),
                from: "apivo <no-reply@example.test>".into(),
                ca,
            });
        },
        false,
    )
    .await;
    confirmed(&server.owner).await;
    let address = json!({ "email": "an@example.test" });
    let (status, body) = server
        .owner
        .call("PATCH", "/me/email", address.clone())
        .await;
    assert_eq!(status, 200, "{body}");
    let (status, body) = server
        .anonymous()
        .call("POST", "/password/forgot", address)
        .await;
    assert_eq!(status, 200, "{body}");
    server
}

/// The sign-in and the letter itself travelled encrypted.
fn only_encrypted_secrets(inbox: &Inbox) {
    let heard = inbox.heard();
    let after = |wanted: &str| {
        let found: Vec<bool> = heard
            .iter()
            .filter(|(_, line)| line.starts_with(wanted))
            .map(|(secure, _)| *secure)
            .collect();
        assert_eq!(found, [true], "{wanted} in {heard:?}");
    };
    after("AUTH PLAIN ");
    after("DATA");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_reset_mail_goes_over_starttls_to_a_server_whose_authority_is_named() {
    let authority = Authority::new();
    let speaks = Speaks::Starttls(Speaks::acceptor(&authority));
    let (inbox, port) = Inbox::speaking(speaks).await;
    let server = asked(port, Security::Starttls, Some(authority.file())).await;
    let sent = inbox.wait(1).await;
    assert_eq!(sent.len(), 1, "{:?}", server.log());
    assert!(sent[0].contains("/reset?code="), "{}", sent[0]);
    only_encrypted_secrets(&inbox);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_reset_mail_goes_over_tls_from_the_start() {
    let authority = Authority::new();
    let (inbox, port) = Inbox::speaking(Speaks::Tls(Speaks::acceptor(&authority))).await;
    let server = asked(port, Security::Tls, Some(authority.file())).await;
    assert_eq!(inbox.wait(1).await.len(), 1, "{:?}", server.log());
    only_encrypted_secrets(&inbox);
}

async fn said(server: &TestServer, wanted: &str) -> String {
    for _ in 0..300 {
        if let Some(line) = server.log().into_iter().find(|line| line.contains(wanted)) {
            return line;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("no {wanted:?} in {:?}", server.log());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_certificate_from_nobody_known_gets_nothing_and_the_log_says_what_to_do() {
    let authority = Authority::new();
    let speaks = Speaks::Starttls(Speaks::acceptor(&authority));
    let (inbox, port) = Inbox::speaking(speaks).await;
    let server = asked(port, Security::Starttls, None).await;
    let line = said(&server, "could not send mail").await;
    assert!(line.contains("mail.ca"), "{line}");
    assert!(inbox.mails().is_empty());
    assert!(
        !inbox
            .heard()
            .iter()
            .any(|(_, line)| line.starts_with("AUTH"))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_mail_server_without_starttls_is_told_neither_password_nor_link() {
    let (inbox, port) = Inbox::serve().await;
    let server = asked(port, Security::Starttls, None).await;
    said(&server, "could not send mail").await;
    assert!(inbox.mails().is_empty());
    let heard = inbox.heard();
    assert!(
        !heard.iter().any(|(_, line)| line.starts_with("AUTH")),
        "{heard:?}"
    );
}
