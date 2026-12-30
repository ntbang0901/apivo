//! Goes over HTTPS to a real server.

use std::time::Duration;

use apivo_http::{Client, ClientConfig};
use apivo_remote::{Browser, Remote, RemoteError, Server, Token, invite};
use apivo_server::testing::{TestServer, WORKSPACE};
use apivo_sync::{Call, Heard};
use apivo_wire::{Login, Pull};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn client() -> Client {
    Client::new(ClientConfig::default()).unwrap()
}

fn server_of(server: &TestServer) -> Server {
    let link = format!(
        "apivo://server?at=https://{}&cert={}",
        server.address, server.pin
    );
    invite(&link).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn signing_in_and_pulling_over_a_pinned_connection() {
    let server = TestServer::start().await;
    let open = Remote::new(client(), server_of(&server), None);
    let hello = open.hello().await.unwrap();
    assert_eq!(hello.api, 1);
    let login = Login {
        login: "an".into(),
        password: server.owner.password.clone(),
        client: apivo_wire::ClientKind::App,
        name: "An's laptop".into(),
        stay: true,
        code: None,
    };
    let signed = open.login(&login).await.unwrap();
    assert_eq!(signed.server, hello.server);
    let remote = Remote::new(
        client(),
        server_of(&server),
        Some(Token::new(signed.token.clone())),
    );
    let spaces = remote.workspaces().await.unwrap();
    assert_eq!(spaces[0].id, WORKSPACE);

    let pull = Pull {
        epoch: "old".into(),
        view: String::new(),
        after: 0,
        limit: Some(10),
        began: None,
    };
    let heard = remote.call(WORKSPACE, Call::Pull(pull)).await.unwrap();
    assert!(matches!(heard, Heard::Forked), "{heard:?}");
    let Heard::Chain(chain) = remote.call(WORKSPACE, Call::Chain).await.unwrap() else {
        panic!("expected the epochs");
    };
    let pull = Pull {
        epoch: chain.last().unwrap().id.clone(),
        view: String::new(),
        after: 0,
        limit: None,
        began: None,
    };
    let heard = remote
        .call(WORKSPACE, Call::Pull(pull.clone()))
        .await
        .unwrap();
    assert!(matches!(heard, Heard::Resync { .. }), "{heard:?}");
    let gone = remote.call("missing", Call::Pull(pull)).await.unwrap();
    assert!(matches!(gone, Heard::Gone), "{gone:?}");

    let feed = remote.changes("", Duration::from_secs(1)).await.unwrap();
    assert_eq!(feed.workspaces[0].id, WORKSPACE);
    let same = remote
        .changes(&feed.tag, Duration::from_secs(1))
        .await
        .unwrap();
    assert_eq!(same.tag, feed.tag);

    remote.logout().await.unwrap();
    let after = remote.workspaces().await;
    assert!(matches!(after, Err(RemoteError::NoKey(_))), "{after:?}");
    let message = format!(
        "{:?} {}",
        Token::new(signed.token.clone()),
        after.unwrap_err()
    );
    assert!(!message.contains(&signed.token));
}

#[tokio::test(flavor = "multi_thread")]
async fn another_certificate_stops_before_anything_is_sent() {
    let server = TestServer::start().await;
    let wrong = Server {
        pin: Some([1; 32]),
        ..server_of(&server)
    };
    let before = server.log().len();
    let remote = Remote::new(client(), wrong, Some(Token::new("s1s_must-not-be-sent")));
    let error = remote.hello().await.unwrap_err();
    assert!(
        matches!(error, RemoteError::WrongServer { seen: Some(_) }),
        "{error}"
    );
    assert_eq!(
        server.log().len(),
        before,
        "the server must receive nothing"
    );
}

/// Asks the program's own listener for `path`, as the browser does after the redirect.
async fn knock(address: &str, path: &str) -> String {
    let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
    let request = format!("GET {path} HTTP/1.1\r\nHost: {address}\r\n\r\n");
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut reply = String::new();
    stream.read_to_string(&mut reply).await.unwrap();
    reply
}

#[tokio::test(flavor = "multi_thread")]
async fn a_browser_sign_in_comes_back_to_this_machine_and_becomes_a_session() {
    let server = TestServer::start().await;
    let target = server_of(&server);
    let waiting = Browser::start(&target, apivo_wire::ClientKind::App, "An's laptop & <co>")
        .await
        .unwrap();
    let opened = url::Url::parse(waiting.url()).unwrap();
    assert_eq!(opened.path(), "/sign-in");

    // The person signs in on the server's page, which sends the browser back here.
    let mut form: Vec<(String, String)> = opened.query_pairs().into_owned().collect();
    form.push(("login".into(), "an".into()));
    form.push(("password".into(), server.owner.password.clone()));
    let body = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(&form)
        .finish();
    let headers = [("content-type", "application/x-www-form-urlencoded")];
    let reply = server
        .anonymous()
        .client
        .send("POST", "/sign-in", &headers, body.into_bytes())
        .await
        .unwrap();
    assert_eq!(reply.status, 303);
    let back = url::Url::parse(reply.headers["location"].to_str().unwrap()).unwrap();
    let local = format!("127.0.0.1:{}", back.port().unwrap());

    let heard = tokio::spawn(waiting.back());
    assert!(
        knock(&local, "/favicon.ico")
            .await
            .starts_with("HTTP/1.1 404")
    );
    assert!(
        knock(&local, "/?code=abc&state=forged")
            .await
            .starts_with("HTTP/1.1 404")
    );
    let done = knock(&local, &format!("/?{}", back.query().unwrap())).await;
    assert!(done.contains("You can close this tab"), "{done}");

    let asked = heard.await.unwrap().unwrap();
    let open = Remote::new(client(), target.clone(), None);
    let signed = open.token(&asked).await.unwrap();
    let remote = Remote::new(client(), target, Some(Token::new(signed.token)));
    assert_eq!(remote.workspaces().await.unwrap()[0].id, WORKSPACE);
}

/// Packing a large server takes far longer than any other answer.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "waits for 31 seconds"]
async fn an_answer_that_takes_longer_than_usual_is_waited_for_when_asked() {
    let slow = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = slow.local_addr().unwrap();
    tokio::spawn(async move {
        let (mut line, _) = slow.accept().await.unwrap();
        let _ = line.read(&mut [0; 4096]).await;
        tokio::time::sleep(Duration::from_secs(31)).await;
        let said = "HTTP/1.1 200 OK\r\ncontent-length: 4\r\n\r\ntrue";
        line.write_all(said.as_bytes()).await.unwrap();
    });
    let server = Server {
        address: url::Url::parse(&format!("http://{address}")).unwrap(),
        pin: None,
    };
    let remote = Remote::new(client(), server, None);
    let work = Duration::from_secs(60);
    let done: Result<bool, _> = remote
        .post_within("/slow", &serde_json::json!({}), work)
        .await;
    assert!(done.unwrap());
}
