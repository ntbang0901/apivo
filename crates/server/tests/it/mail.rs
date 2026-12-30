//! A forgotten password: the address on the account, the mailed link and the page it opens.

use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use apivo_server::{
    config::{Mail, Security},
    testing::{Person, Reply, TestServer},
};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::TcpListener,
};

use crate::support::confirmed;

/// A mail server that keeps what it is given.
#[derive(Clone, Default)]
struct Inbox(Arc<Mutex<Vec<String>>>);

impl Inbox {
    async fn serve() -> (Self, u16) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let kept = Self::default();
        let keep = kept.clone();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let keep = keep.clone();
                tokio::spawn(async move {
                    let (read, mut write) = stream.into_split();
                    let mut lines = BufReader::new(read).lines();
                    let mut data: Option<String> = None;
                    write.write_all(b"220 test\r\n").await.ok();
                    while let Ok(Some(line)) = lines.next_line().await {
                        let answer = match &mut data {
                            Some(body) if line != "." => {
                                body.push_str(&line);
                                body.push('\n');
                                continue;
                            }
                            Some(_) => {
                                keep.0.lock().unwrap().extend(data.take());
                                "250 kept"
                            }
                            None if line == "DATA" => {
                                data = Some(String::new());
                                "354 go on"
                            }
                            None if line == "QUIT" => "221 bye",
                            None => "250 ok",
                        };
                        write
                            .write_all(format!("{answer}\r\n").as_bytes())
                            .await
                            .ok();
                    }
                });
            }
        });
        (kept, port)
    }

    /// The mails so far, unfolded from quoted-printable.
    fn mails(&self) -> Vec<String> {
        let raw = self.0.lock().unwrap().clone();
        raw.iter()
            .map(|mail| mail.replace("=\n", "").replace("=3D", "="))
            .collect()
    }

    /// Waits for mail number `count`, then a moment longer in case there are more.
    async fn wait(&self, count: usize) -> Vec<String> {
        for _ in 0..200 {
            if self.mails().len() >= count {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
        self.mails()
    }
}

async fn mailing() -> (TestServer, Inbox) {
    let (mails, port) = Inbox::serve().await;
    let server = TestServer::start_with(
        |config| {
            config.mail = Some(Mail {
                host: "127.0.0.1".into(),
                port,
                security: Security::None,
                user: None,
                password_file: None,
                from: "apivo <no-reply@example.test>".into(),
            });
        },
        false,
    )
    .await;
    (server, mails)
}

async fn set_email(who: &Person, email: &str) -> (u16, Value) {
    who.call("PATCH", "/me/email", json!({ "email": email }))
        .await
}

async fn forgot(server: &TestServer, email: &str) -> (u16, Value) {
    server
        .anonymous()
        .call("POST", "/password/forgot", json!({ "email": email }))
        .await
}

/// The path of the link in a mail.
fn link(server: &TestServer, mail: &str) -> String {
    let start = format!("https://{}", server.address);
    let line = mail
        .lines()
        .find(|line| line.starts_with(&start))
        .unwrap_or_else(|| panic!("{mail}"));
    line[start.len()..].into()
}

async fn submit(server: &TestServer, link: &str, password: &str, again: &str) -> Reply {
    let code = link.split_once("code=").unwrap().1;
    let body = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs([("code", code), ("password", password), ("again", again)])
        .finish();
    let origin = format!("https://{}", server.address);
    let headers = [
        ("content-type", "application/x-www-form-urlencoded"),
        ("origin", origin.as_str()),
    ];
    let client = server.anonymous().client;
    client
        .send("POST", "/reset", &headers, body.into_bytes())
        .await
        .unwrap()
}

fn text(reply: &Reply) -> String {
    String::from_utf8(reply.body.clone()).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_without_mail_says_so_instead_of_promising_a_link() {
    let server = TestServer::start().await;
    let (status, hello) = server.anonymous().get("/hello").await;
    assert_eq!((status, &hello["passwordMail"]), (200, &json!(false)));
    let (status, body) = forgot(&server, "an@example.test").await;
    assert_eq!(status, 400, "{body}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_forgotten_password_is_chosen_again_from_the_mailed_link() {
    let (server, mails) = mailing().await;
    let (_, hello) = server.anonymous().get("/hello").await;
    assert_eq!(hello["passwordMail"], true);
    let owner = &server.owner;
    // Whoever holds a stolen session must not be able to point the link at themselves.
    let (status, body) = set_email(owner, "thief@example.test").await;
    assert_eq!(status, 403, "{body}");
    confirmed(owner).await;
    assert_eq!(set_email(owner, "not an address").await.0, 400);
    assert_eq!(set_email(owner, " An@Example.test ").await.0, 200);
    let (_, me) = owner.get("/me").await;
    assert_eq!(me["account"]["email"], "an@example.test");

    // The same answer, in the same time, whether the address is somebody's or not.
    let timed = async |email: &str| {
        let started = Instant::now();
        let reply = forgot(&server, email).await;
        (reply, started.elapsed())
    };
    let (mut known, mut unknown) = (vec![], vec![]);
    for _ in 0..3 {
        let (reply, took) = timed("AN@example.test").await;
        let (other, other_took) = timed("nobody@example.test").await;
        assert_eq!(reply, other);
        assert_eq!(reply.0, 200);
        known.push(took);
        unknown.push(other_took);
    }
    known.sort();
    unknown.sort();
    assert!(known[1].abs_diff(unknown[1]) < Duration::from_millis(25));
    let sent = mails.wait(3).await;
    assert_eq!(
        sent.len(),
        3,
        "one for each time the real address was asked"
    );
    // Three in an hour is all an address gets.
    assert_eq!(forgot(&server, "an@example.test").await.0, 200);
    assert_eq!(mails.wait(3).await.len(), 3);
    server.clock.advance(Duration::from_secs(60 * 60 + 1));
    forgot(&server, "an@example.test").await;
    let sent = mails.wait(4).await;
    assert_eq!(sent.len(), 4);
    assert!(sent[3].contains("To: an@example.test"), "{}", sent[3]);

    // Only the newest link works.
    let (old, new) = (link(&server, &sent[2]), link(&server, &sent[3]));
    let anonymous = server.anonymous();
    let page = anonymous.send("GET", &old, vec![]).await;
    assert!(text(&page).contains("already used or has expired"));
    let page = anonymous.send("GET", &new, vec![]).await;
    assert!(
        text(&page).contains("New password again"),
        "{}",
        text(&page)
    );
    let policy = page.headers["content-security-policy"].to_str().unwrap();
    assert!(policy.starts_with("default-src 'none'"), "{policy}");

    let chosen = "a new and long passphrase 🚀";
    let reply = submit(&server, &new, chosen, "something else entirely").await;
    assert!(text(&reply).contains("not the same"), "{}", text(&reply));
    let reply = submit(&server, &new, "short", "short").await;
    assert!(text(&reply).contains("at least 12"), "{}", text(&reply));
    let reply = submit(&server, &new, chosen, chosen).await;
    assert!(
        text(&reply).contains("password is changed"),
        "{}",
        text(&reply)
    );
    // Signed out everywhere, and the link is spent.
    assert_eq!(owner.get("/me").await.0, 401);
    let again = submit(&server, &new, chosen, chosen).await;
    assert!(text(&again).contains("already used or has expired"));
    let body = json!({ "login": owner.login, "password": chosen, "client": "app", "name": "x" });
    let (status, body) = anonymous.call("POST", "/login", body).await;
    assert_eq!(status, 200, "{body}");
}

#[tokio::test(flavor = "multi_thread")]
async fn changing_the_address_stops_the_link_already_sent() {
    let (server, mails) = mailing().await;
    confirmed(&server.owner).await;
    set_email(&server.owner, "an@example.test").await;
    forgot(&server, "an@example.test").await;
    let sent = mails.wait(1).await;
    let old = link(&server, &sent[0]);
    set_email(&server.owner, "").await;
    let page = server.anonymous().send("GET", &old, vec![]).await;
    assert!(text(&page).contains("already used or has expired"));
    forgot(&server, "an@example.test").await;
    assert_eq!(mails.wait(1).await.len(), 1);
}
