//! Goes over HTTPS to a real server.

use std::time::Duration;

use s1post_http::{Client, ClientConfig};
use s1post_remote::{Remote, RemoteError, Server, Token, invite};
use s1post_server::testing::{TestServer, WORKSPACE};
use s1post_sync::{Call, Heard};
use s1post_wire::{Login, Pull};

fn client() -> Client {
    Client::new(ClientConfig::default()).unwrap()
}

fn server_of(server: &TestServer) -> Server {
    let link = format!(
        "s1post://server?at=https://{}&cert={}",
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
        client: s1post_wire::ClientKind::App,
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
