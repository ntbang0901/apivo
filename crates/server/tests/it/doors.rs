//! Sweeps every route: no route with a key lets through a caller without one, an unrelated person,
//! a revoked key or a read-only key. Adding a route puts it into this test.

use apivo_access::Act;
use apivo_server::{
    door::{Door, Endpoint, Target},
    endpoints,
    testing::{Person, TestServer},
};
use serde_json::{Value, json};
use std::time::Duration;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    time::timeout,
};

use crate::support::{key, push, request_op};

/// A copy of the routes without a key. Adding one turns this red: think first, then change it here.
const OPEN: &[&str] = &[
    "GET /healthz",
    "GET /api/v1/hello",
    "POST /api/v1/login",
    "POST /api/v1/password/reset",
    "POST /api/v1/password/forgot",
    "GET /sign-in",
    "POST /sign-in",
    "POST /api/v1/token",
    "GET /reset",
    "POST /reset",
];

struct Ids {
    session: String,
    key: String,
    hash: String,
}

fn filled(endpoint: &Endpoint, workspace: &str, item: &str, ids: &Ids) -> String {
    let id = if endpoint.path.contains("/sessions/") {
        &ids.session
    } else if endpoint.path.contains("/keys/") {
        &ids.key
    } else {
        item
    };
    let path = endpoint
        .path
        .replace("{ws}", workspace)
        .replace("{id}", id)
        .replace("{seq}", "1")
        .replace("{sha256}", &ids.hash);
    let query = if path.ends_with(&ids.hash) {
        format!("?item={item}")
    } else {
        String::new()
    };
    path + &query
}

async fn call(who: &Person, endpoint: &Endpoint, path: &str) -> (u16, Value) {
    let method = endpoint.method.as_str();
    let body = match method {
        "GET" | "DELETE" | "HEAD" => vec![],
        // A broken body: a route with a key has to refuse because of the key before reading it.
        _ => b"{ hong".to_vec(),
    };
    let reply = who.send(method, path, body).await;
    (reply.status, reply.json())
}

fn without_request_id(mut body: Value) -> Value {
    if let Some(error) = body.get_mut("error").and_then(Value::as_object_mut) {
        error.remove("requestId");
    }
    body
}

#[tokio::test(flavor = "multi_thread")]
async fn every_way_in_asks_for_its_lock() {
    let server = TestServer::start().await;
    let owner = server.owner.clone();
    let (status, body) = push(&server, &owner, vec![request_op("c1", None, "Orders")]).await;
    assert_eq!(status, 200, "{body}");
    let stranger = server.person("la", None).await;
    let (read_only, _) = key(&owner, json!({ "acts": "read" })).await;
    let (revoked, revoked_id) = key(&owner, json!({})).await;
    let (status, _) = owner
        .call("DELETE", &format!("/keys/{revoked_id}"), Value::Null)
        .await;
    assert_eq!(status, 200);
    let (_, sessions) = owner.get("/sessions").await;
    let ids = Ids {
        session: sessions[0]["id"].as_str().unwrap().into(),
        key: revoked_id,
        hash: "a".repeat(64),
    };

    let open: Vec<String> = endpoints()
        .iter()
        .filter(|endpoint| matches!(endpoint.door, Door::Open(_)))
        .map(|endpoint| format!("{} {}", endpoint.method, endpoint.path))
        .collect();
    assert_eq!(open, OPEN);

    for endpoint in endpoints() {
        if matches!(endpoint.door, Door::Open(_)) {
            continue;
        }
        let name = format!("{} {}", endpoint.method, endpoint.path);
        let head = endpoint.method == "HEAD";
        let path = filled(&endpoint, "w-1", "c1", &ids);

        let (status, _) = call(&server.anonymous(), &endpoint, &path).await;
        assert_eq!(status, 401, "no key: {name}");
        let (status, _) = call(&revoked, &endpoint, &path).await;
        assert_eq!(status, 401, "revoked key: {name}");

        match endpoint.door {
            Door::Key(act, target) => {
                // A stranger has no team, so they can only name the owner's team.
                let path = match target {
                    Target::Team => format!("{path}?team={}", server.team),
                    _ => path,
                };
                let (status, hidden) = call(&stranger, &endpoint, &path).await;
                assert_eq!(status, 404, "stranger: {name} {hidden}");
                let made_up = filled(&endpoint, "w-made-up", "made-up", &ids);
                let made_up = match target {
                    Target::Team => format!("{made_up}?team=made-up"),
                    _ => made_up,
                };
                let (status, missing) = call(&stranger, &endpoint, &made_up).await;
                assert_eq!(status, 404, "made-up ID: {name}");
                if !head {
                    assert_eq!(
                        without_request_id(hidden),
                        without_request_id(missing),
                        "hidden differs from missing: {name}"
                    );
                }
                if !matches!(act, Act::See | Act::Read | Act::Audit) {
                    let (status, body) = call(&read_only, &endpoint, &path).await;
                    assert!([403, 404].contains(&status), "read-only key: {name} {body}");
                }
            }
            Door::Session if endpoint.path.contains("{id}") => {
                let (status, body) = stranger_on(&stranger, &endpoint, &path).await;
                assert_eq!(status, 404, "someone else's ID: {name} {body}");
            }
            _ => {}
        }
    }
    let (_, sessions) = owner.get("/sessions").await;
    assert_eq!(
        sessions.as_array().unwrap().len(),
        1,
        "the owner's session is intact"
    );
}

/// A `session` route reads the body before looking up the ID, so the stranger has to send a
/// well-formed body.
async fn stranger_on(who: &Person, endpoint: &Endpoint, path: &str) -> (u16, Value) {
    let method = endpoint.method.as_str();
    let body = match method {
        "GET" | "DELETE" => Value::Null,
        _ => json!({}),
    };
    who.call(method, path.trim_start_matches("/api/v1"), body)
        .await
}

#[tokio::test]
async fn a_key_that_only_reads_pushes_nothing() {
    let server = TestServer::start().await;
    let (read_only, _) = key(&server.owner, json!({ "acts": "read" })).await;
    let (status, body) = push(&server, &read_only, vec![request_op("c1", None, "x")]).await;
    assert_eq!(
        (status, body["ops"][0].as_str()),
        (200, Some("denied")),
        "{body}"
    );
}

/// Sends a head announcing a 9 MB body without sending it, then sees what the server says.
async fn announce(who: &Person) -> String {
    let mut stream = who.client.connect().await.unwrap();
    let head = format!(
        "POST /api/v1/workspaces/w-1/push HTTP/1.1\r\nHost: apivo\r\n\
         Authorization: Bearer {}\r\nContent-Length: {}\r\n\r\n",
        who.token,
        9 << 20
    );
    stream.write_all(head.as_bytes()).await.unwrap();
    let mut answer = vec![0; 1024];
    let answered = timeout(Duration::from_secs(3), stream.read(&mut answer)).await;
    let read = answered
        .expect("the server is waiting to read the body")
        .unwrap();
    String::from_utf8_lossy(&answer[..read]).into_owned()
}

#[tokio::test]
async fn someone_without_the_right_is_answered_before_their_body_is_read() {
    let server = TestServer::start().await;
    let stranger = server.person("la", None).await;
    let answer = announce(&stranger).await;
    assert!(answer.starts_with("HTTP/1.1 404"), "{answer}");
    let answer = announce(&server.anonymous()).await;
    assert!(answer.starts_with("HTTP/1.1 401"), "{answer}");
}

#[tokio::test]
async fn a_body_over_the_limit_is_told_so_and_the_sender_hears_it() {
    let server = TestServer::start().await;
    let big = vec![b'x'; 9 << 20];
    for _ in 0..3 {
        let reply = server
            .owner
            .send("POST", "/api/v1/workspaces/w-1/push", big.clone())
            .await;
        assert_eq!(reply.status, 413);
        assert_eq!(reply.json()["error"]["code"], "tooLarge");
    }
}

#[tokio::test]
async fn a_stranger_may_not_send_a_large_body_to_a_way_in_without_a_key() {
    let server = TestServer::start().await;
    let big = format!("{{\"login\": \"{}\"}}", "x".repeat(100_000));
    let reply = server
        .anonymous()
        .send("POST", "/api/v1/login", big.into_bytes())
        .await;
    assert_eq!(reply.status, 413);
}

#[tokio::test]
async fn health_hello_and_the_description_of_every_way_in() {
    let server = TestServer::start().await;
    let nobody = server.anonymous();
    let reply = nobody.send("GET", "/healthz", vec![]).await;
    assert_eq!(
        (reply.status, reply.body.as_slice()),
        (200, b"ok".as_slice())
    );
    let (status, hello) = nobody.get("/hello").await;
    assert_eq!(status, 200);
    assert_eq!(hello["api"], 1);
    assert_eq!(hello["signIn"], json!(["password", "browser"]));
    assert!(hello.get("version").is_none());

    let (status, _) = nobody.get("/openapi.json").await;
    assert_eq!(status, 401);
    let (status, api) = server.owner.get("/openapi.json").await;
    assert_eq!(status, 200);
    assert_eq!(api["openapi"], "3.0.3");
    for endpoint in endpoints() {
        let method = endpoint.method.as_str().to_lowercase();
        assert!(
            api["paths"][endpoint.path][&method].is_object(),
            "{method} {}",
            endpoint.path
        );
    }
    let pull = &api["paths"]["/api/v1/workspaces/{ws}/pull"]["get"]["parameters"];
    let names: Vec<&str> = pull
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["name"].as_str().unwrap())
        .collect();
    assert!(
        names.contains(&"ws") && names.contains(&"after"),
        "{names:?}"
    );
    // Also what a raw route reads from the query, and where rights are asked outside the path.
    for (path, method, name) in [
        ("/api/v1/audit", "get", "format"),
        ("/api/v1/audit", "get", "team"),
        ("/api/v1/workspaces/{ws}/blobs/{sha256}", "put", "item"),
    ] {
        let told = api["paths"][path][method]["parameters"].as_array().unwrap();
        assert!(told.iter().any(|one| one["name"] == name), "{path} {name}");
    }
}

#[tokio::test]
async fn unknown_paths_and_foreign_web_pages_are_turned_away() {
    let server = TestServer::start().await;
    let owner = &server.owner;
    let (status, body) = owner.get("/missing").await;
    assert_eq!(
        (status, body["error"]["code"].as_str()),
        (404, Some("notFound"))
    );
    let reply = owner.send("PUT", "/api/v1/me", vec![]).await;
    assert_eq!(reply.status, 404);
    assert!(reply.headers.contains_key("x-request-id"));
    assert!(!reply.headers.contains_key("access-control-allow-origin"));

    let bearer = format!("Bearer {}", owner.token);
    let own = format!("https://{}", server.address);
    for (origin, expected) in [("https://trang-la.test", 403), ("null", 403), (&own, 200)] {
        let headers = [("authorization", bearer.as_str()), ("origin", origin)];
        let reply = owner
            .client
            .send("GET", "/api/v1/me", &headers, vec![])
            .await
            .unwrap();
        assert_eq!(reply.status, expected, "{origin}");
    }
    // Keys are not accepted in the query or a cookie.
    let path = format!("/api/v1/me?token={}", owner.token);
    let cookie = format!("token={}", owner.token);
    let reply = owner
        .client
        .send("GET", &path, &[("cookie", cookie.as_str())], vec![])
        .await
        .unwrap();
    assert_eq!(reply.status, 401);
}

#[tokio::test]
async fn a_path_that_is_not_text_gets_the_same_kind_of_answer_as_any_other() {
    let server = TestServer::start().await;
    let path = "/api/v1/workspaces/%FF/pull";
    for (who, status) in [(&server.anonymous(), 401), (&server.owner, 404)] {
        let reply = who.send("GET", path, vec![]).await;
        assert_eq!(reply.status, status);
        let id = reply.json()["error"]["requestId"].clone();
        assert_eq!(id, reply.headers["x-request-id"].to_str().unwrap());
        assert!(server.log().join("\n").contains(id.as_str().unwrap()));
    }
}

#[tokio::test]
async fn made_up_names_do_not_fill_the_audit_log() {
    let server = TestServer::start().await;
    let long = "x".repeat(20_000);
    let path = format!("/workspaces/{long}");
    assert_eq!(server.owner.get(&path).await.0, 404);
    let app = server.app();
    app.denials
        .flush(&app.store.writer, app.clock.now() + 120_000)
        .await
        .unwrap();
    let longest: i64 = server
        .write(|tx| {
            Ok(tx
                .db
                .query_row("SELECT max(length(place)) FROM audit", [], |r| r.get(0))?)
        })
        .await;
    assert!(longest < 200, "{longest}");
}
