//! Passwords, tokens and secret variable values are stored nowhere; item content never reaches the log.

use std::path::Path;

use apivo_server::testing::{TestServer, two_factor_code};
use serde_json::{Value, json};

use crate::support::{confirmed, key, push, request_op};

fn files_under(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut found = vec![];
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(files_under(&path));
        } else {
            found.push((path.display().to_string(), std::fs::read(&path).unwrap()));
        }
    }
    found
}

fn holds(bytes: &[u8], needle: &str) -> bool {
    bytes
        .windows(needle.len())
        .any(|part| part == needle.as_bytes())
}

#[tokio::test(flavor = "multi_thread")]
async fn passwords_tokens_and_secrets_are_written_nowhere_and_content_stays_out_of_the_log() {
    let mut server = TestServer::start().await;
    let an = server.owner.clone();
    let linh = server.person("linh", Some("editor")).await;
    let content = "PRIVATE-CONTENT-7f3a91";
    let value = "SECRET-VALUE-0c55d2";
    let typed = "TYPED-IN-PASSWORD-BOX-b81e4";
    let new_password = format!("{}-changed-9a2c", linh.password);

    let item = "ITEM-ID-9d1f";
    assert_eq!(
        push(&server, &an, vec![request_op(item, None, content)])
            .await
            .0,
        200
    );
    assert_eq!(
        an.get(&format!("/workspaces/w-1/items/{item}/versions"))
            .await
            .0,
        200
    );
    let secret = json!({ "id": "e1", "kind": "environment", "place": { "order": 1 },
        "content": { "kind": "environment", "name": content,
                     "variables": [{ "name": "k", "secret": true, "value": value }] } });
    let (_, body) = push(&server, &an, vec![secret]).await;
    assert_eq!(body["ops"][0], "invalid");
    // A body read error quotes the value back to the sender, but it must not reach the log.
    let broken = format!("{{\"id\": \"p\", \"epoch\": \"{content}\", \"ops\": \"{value}\"}}");
    let reply = an
        .send("POST", "/api/v1/workspaces/w-1/push", broken.into_bytes())
        .await;
    assert_eq!(reply.status, 400);
    let (status, _) = an
        .call(
            "GET",
            &format!("/workspaces/w-1/pull?epoch={content}&after={value}"),
            Value::Null,
        )
        .await;
    assert_eq!(status, 400);

    let nobody = server.anonymous();
    let login = json!({ "login": "linh", "password": typed });
    assert_eq!(nobody.call("POST", "/login", login).await.0, 401);
    let login = json!({ "login": "linh", "password": linh.password });
    let (_, signed) = nobody.call("POST", "/login", login).await;
    let session = signed["token"].as_str().unwrap().to_owned();
    let change = json!({ "old": linh.password, "new": new_password });
    assert_eq!(linh.call("POST", "/me/password", change).await.0, 200);
    confirmed(&an).await;
    let (ci, id) = key(&an, json!({})).await;
    let (_, rotated) = an
        .call("POST", &format!("/keys/{id}/rotate"), json!({}))
        .await;
    let newest = rotated["token"].as_str().unwrap().to_owned();
    assert_eq!(ci.get("/me").await.0, 401);
    assert_eq!(an.get(&format!("/keys/{newest}")).await.0, 404);
    assert_eq!(an.with("s1k_not-a-key-12345").get("/me").await.0, 401);
    let code = server
        .write(|tx| {
            let account: String =
                tx.db
                    .query_row("SELECT id FROM account WHERE login = 'linh'", [], |r| {
                        r.get(0)
                    })?;
            apivo_server::account::login::issue_reset(tx.db, tx.now, &account)
        })
        .await;
    let app = server.app();
    app.denials
        .flush(&app.store.writer, app.clock.now() + 120_000)
        .await
        .unwrap();
    server.stop().await;

    let log = server.log().join("\n");
    let files = files_under(server.data());
    assert!(
        log.contains("/api/v1/workspaces/{ws}/push"),
        "the log must have the route as declared"
    );
    assert!(!log.contains(item), "IDs in the path do not reach the log");
    let secrets = [
        &an.password,
        &an.token,
        &linh.password,
        &linh.token,
        &new_password,
        &session,
        &ci.token,
        &newest,
        &code,
        &typed.to_owned(),
        &value.to_owned(),
    ];
    for secret in secrets {
        assert!(!log.contains(secret.as_str()), "in the log: {secret}");
        for (name, bytes) in &files {
            assert!(!holds(bytes, secret), "in {name}: {secret}");
        }
    }
    assert!(!log.contains(content), "item content in the log");
    // Check the search itself: item content must be found in the store.
    assert!(files.iter().any(|(_, bytes)| holds(bytes, content)));
}

#[tokio::test(flavor = "multi_thread")]
async fn two_factor_secrets_and_the_tokens_of_a_pipeline_are_written_nowhere() {
    let mut server = TestServer::start().await;
    let an = server.owner.clone();
    confirmed(&an).await;
    let post = async |path: &str, body: Value| {
        let (status, body) = an.call("POST", path, body).await;
        assert_eq!(status, 200, "{path}: {body}");
        body
    };
    let setup = post("/me/second-factor/start", json!({})).await;
    let secret = setup["secret"].as_str().unwrap().to_owned();
    let code = two_factor_code(&secret, server.clock.now());
    let done = post("/me/second-factor/confirm", json!({ "code": code })).await;
    let codes: Vec<String> = serde_json::from_value(done["codes"].clone()).unwrap();
    let login = json!({ "login": an.login, "password": an.password, "code": codes[0] });
    let (status, signed) = server.anonymous().call("POST", "/login", login).await;
    assert_eq!(status, 200, "{signed}");

    let new = json!({ "name": "Orders CI", "role": "developer" });
    let service = post("/service-accounts", new).await;
    let path = format!("/service-accounts/{}/keys", service["id"].as_str().unwrap());
    let made = post(&path, json!({ "name": "pipeline", "limits": {} })).await;
    let key = made["token"].as_str().unwrap().to_owned();
    let (status, short) = an.with(&key).call("POST", "/token/short", json!({})).await;
    assert_eq!(status, 200, "{short}");
    server.stop().await;

    let mut secrets = codes;
    // Also as it would look without its dashes, which is how a typed code is read.
    secrets.extend(secrets.clone().iter().map(|code| code.replace('-', "")));
    secrets.extend([secret, key]);
    secrets.push(short["token"].as_str().unwrap().into());
    secrets.push(signed["token"].as_str().unwrap().into());
    let log = server.log().join("\n");
    let files = files_under(server.data());
    for secret in &secrets {
        assert!(!log.contains(secret.as_str()), "in the log: {secret}");
        for (name, bytes) in &files {
            assert!(!holds(bytes, secret), "in {name}: {secret}");
        }
    }
    // Check the search itself.
    assert!(files.iter().any(|(_, bytes)| holds(bytes, "Orders CI")));
}
