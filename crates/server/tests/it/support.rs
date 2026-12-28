use s1post_server::testing::{Person, TestServer};
use serde_json::{Value, json};

/// A session of `who` that just re-entered the password, so it can do sensitive things.
pub async fn confirmed(who: &Person) -> &Person {
    let (status, body) = who
        .call("POST", "/me/confirm", json!({ "password": who.password }))
        .await;
    assert_eq!(status, 200, "{body}");
    who
}

/// A new API key of `who`; returns the caller using that key and the key's ID.
pub async fn key(who: &Person, limits: Value) -> (Person, String) {
    confirmed(who).await;
    let (status, body) = who
        .call(
            "POST",
            "/keys",
            json!({ "name": "test key", "limits": limits }),
        )
        .await;
    assert_eq!(status, 200, "{body}");
    (
        who.with(body["token"].as_str().unwrap()),
        body["key"]["id"].as_str().unwrap().into(),
    )
}

pub fn request_op(id: &str, parent: Option<&str>, name: &str) -> Value {
    let kind = if parent.is_some() {
        "request"
    } else {
        "collection"
    };
    json!({
        "id": id, "kind": kind,
        "content": { "kind": kind, "name": name },
        "place": { "parent": parent, "order": 1 },
    })
}

pub async fn epoch(server: &TestServer, who: &Person) -> String {
    let (status, body) = who.get("/workspaces/w-1/chain").await;
    assert_eq!(status, 200, "{body}");
    let _ = server;
    body.as_array().unwrap().last().unwrap()["id"]
        .as_str()
        .unwrap()
        .into()
}

/// Pushes a new pack and returns the answer.
pub async fn push(server: &TestServer, who: &Person, ops: Vec<Value>) -> (u16, Value) {
    let epoch = epoch(server, &server.owner).await;
    let id = format!("{:x}", rand_id());
    who.call(
        "POST",
        "/workspaces/w-1/push",
        json!({ "id": id, "epoch": epoch, "ops": ops }),
    )
    .await
}

fn rand_id() -> u128 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    u128::from(NEXT.fetch_add(1, Ordering::Relaxed))
}
