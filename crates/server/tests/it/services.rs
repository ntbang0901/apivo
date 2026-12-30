//! Service accounts and the one-hour tokens their keys can be traded for.

use std::time::Duration;

use apivo_server::testing::{Person, TestServer, WORKSPACE};
use serde_json::{Value, json};

use crate::{
    support::{confirmed, push, request_op},
    team::member,
};

async fn made(server: &TestServer, name: &str, role: &str) -> String {
    let new = json!({ "name": name, "role": role, "workspace": WORKSPACE });
    let (status, body) = server.owner.call("POST", "/service-accounts", new).await;
    assert_eq!(status, 200, "{body}");
    body["id"].as_str().unwrap().to_owned()
}

/// A key of the service account: the caller using it and the key's ID.
async fn key_of(server: &TestServer, service: &str) -> (Person, String) {
    let path = format!("/service-accounts/{service}/keys");
    let new = json!({ "name": "CI đơn hàng", "days": 30 });
    let (status, body) = server.owner.call("POST", &path, new).await;
    assert_eq!(status, 200, "{body}");
    let key = server.owner.with(body["token"].as_str().unwrap());
    (key, body["key"]["id"].as_str().unwrap().to_owned())
}

async fn status_of(who: &Person) -> u16 {
    who.get("/me").await.0
}

#[tokio::test(flavor = "multi_thread")]
async fn a_service_account_has_its_own_role_and_its_keys_follow_it() {
    let server = TestServer::start().await;
    let owner = &server.owner;
    let new = json!({ "name": "Deploy", "role": "viewer", "workspace": WORKSPACE });
    let (status, body) = owner.call("POST", "/service-accounts", new).await;
    assert_eq!(
        body["error"]["detail"]["need"], "password",
        "{status} {body}"
    );
    confirmed(owner).await;
    let id = made(&server, "Deploy", "viewer").await;
    let (key, _) = key_of(&server, &id).await;

    let (status, me) = key.get("/me").await;
    assert_eq!(status, 200, "{me}");
    assert_eq!(me["account"]["kind"], "service");
    assert_eq!(me["account"]["name"], "Deploy");
    assert_eq!(me["account"]["login"], Value::Null);
    let path = format!("/workspaces/{WORKSPACE}");
    assert_eq!(key.get(&path).await.0, 200);
    let rename = json!({ "name": "Mine" });
    assert_eq!(key.call("PATCH", &path, rename).await.0, 403);

    let one = format!("/service-accounts/{id}");
    let off = json!({ "active": false });
    let (status, body) = owner.call("PATCH", &one, off).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(status_of(&key).await, 401);
    let on = json!({ "active": true, "name": "Deploy 2", "role": "admin",
                     "workspace": WORKSPACE });
    let (status, body) = owner.call("PATCH", &one, on).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["name"], "Deploy 2");
    assert_eq!(body["role"], "admin");
    assert_eq!(body["workspaceName"], "Shared");
    assert_eq!(body["keys"], 1);
    assert_eq!(status_of(&key).await, 200);
    let rename = json!({ "name": "Shared" });
    assert_eq!(key.call("PATCH", &path, rename).await.0, 200);

    let (status, keys) = owner.get(&format!("{one}/keys")).await;
    assert_eq!(status, 200, "{keys}");
    assert_eq!(keys.as_array().unwrap().len(), 1);

    let (status, body) = owner.call("DELETE", &one, Value::Null).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(status_of(&key).await, 401);
    let (_, list) = owner.get("/service-accounts").await;
    assert_eq!(list, json!([]));
    assert_eq!(owner.get(&format!("{one}/keys")).await.0, 404);
}

#[tokio::test(flavor = "multi_thread")]
async fn only_those_who_manage_keys_see_or_make_service_accounts() {
    let server = TestServer::start().await;
    confirmed(&server.owner).await;
    let id = made(&server, "Deploy", "editor").await;
    let developer = server.person("binh", Some("editor")).await;
    let stranger = server.person("la", None).await;
    for who in [&developer, &stranger] {
        confirmed(who).await;
        let new = json!({ "name": "Mine", "role": "admin", "workspace": WORKSPACE });
        for (method, path, body) in [
            ("GET", "/service-accounts".to_owned(), Value::Null),
            ("POST", "/service-accounts".to_owned(), new.clone()),
            ("DELETE", format!("/service-accounts/{id}"), Value::Null),
            ("GET", format!("/service-accounts/{id}/keys"), Value::Null),
            (
                "POST",
                format!("/service-accounts/{id}/keys"),
                json!({ "name": "x" }),
            ),
        ] {
            let (status, answer) = who.call(method, &path, body).await;
            assert!(
                [403, 404].contains(&status),
                "{method} {path}: {status} {answer}"
            );
        }
    }
    let (_, list) = server.owner.get("/service-accounts").await;
    assert_eq!(list.as_array().unwrap().len(), 1, "{list}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_short_token_dies_within_the_hour_and_with_the_key_it_came_from() {
    let server = TestServer::start().await;
    let owner = &server.owner;
    confirmed(owner).await;
    let id = made(&server, "Deploy", "editor").await;
    let (key, key_id) = key_of(&server, &id).await;

    let traded = async || {
        let (status, body) = key.call("POST", "/token/short", json!({})).await;
        assert_eq!(status, 200, "{body}");
        let token = body["token"].as_str().unwrap().to_owned();
        assert!(token.starts_with("s1t_"), "not a short token");
        key.with(&token)
    };
    let short = traded().await;
    let (status, me) = short.get("/me").await;
    assert_eq!(status, 200, "{me}");
    assert_eq!(me["account"]["name"], "Deploy");
    assert!(me["key"]["limits"].get("from").is_none(), "{me}");
    // It makes no keys and no further tokens.
    let new = json!({ "name": "more" });
    assert_eq!(short.call("POST", "/keys", new).await.0, 403);
    assert_eq!(short.call("POST", "/token/short", json!({})).await.0, 403);
    // Only a service account's key can be traded.
    assert_eq!(owner.call("POST", "/token/short", json!({})).await.0, 403);
    let (_, made) = owner.call("POST", "/keys", json!({ "name": "mine" })).await;
    let mine = owner.with(made["token"].as_str().unwrap());
    assert_eq!(mine.call("POST", "/token/short", json!({})).await.0, 403);

    server.clock.advance(Duration::from_secs(59 * 60));
    assert_eq!(status_of(&short).await, 200);
    server.clock.advance(Duration::from_secs(2 * 60));
    assert_eq!(status_of(&short).await, 401);

    let short = traded().await;
    let account = format!("/service-accounts/{id}");
    confirmed(owner).await;
    owner
        .call("PATCH", &account, json!({ "active": false }))
        .await;
    assert_eq!(status_of(&short).await, 401);
    owner
        .call("PATCH", &account, json!({ "active": true }))
        .await;
    assert_eq!(status_of(&short).await, 200);
    let (status, body) = owner
        .call("DELETE", &format!("/keys/{key_id}"), Value::Null)
        .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(status_of(&short).await, 401);
}

async fn collections(who: &Person) -> Value {
    let path = format!("/workspaces/{WORKSPACE}/collections");
    let (status, body) = who.get(&path).await;
    assert_eq!(status, 200, "{body}");
    body
}

async fn items(who: &Person) -> Value {
    who.get(&format!("/workspaces/{WORKSPACE}")).await.1["items"].clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_service_account_can_be_kept_to_one_collection() {
    let server = TestServer::start().await;
    let owner = &server.owner;
    let both = vec![
        request_op("c-orders", None, "Orders"),
        request_op("c-billing", None, "Hóa đơn"),
    ];
    let (status, body) = push(&server, owner, both).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(
        collections(owner).await,
        json!([{ "id": "c-billing", "name": "Hóa đơn" }, { "id": "c-orders", "name": "Orders" }])
    );
    confirmed(owner).await;
    let asked = |role: &str, root: &str| json!({ "name": "CI", "role": role, "workspace": WORKSPACE, "root": root });
    let (status, body) = owner
        .call("POST", "/service-accounts", asked("admin", "c-orders"))
        .await;
    assert_eq!(status, 400, "{body}");
    let (status, body) = owner
        .call("POST", "/service-accounts", asked("viewer", "c-gone"))
        .await;
    assert_eq!(status, 404, "{body}");
    let (_, list) = owner.get("/service-accounts").await;
    assert_eq!(list, json!([]), "a refused role leaves no account behind");

    let (status, body) = owner
        .call("POST", "/service-accounts", asked("editor", "c-orders"))
        .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["workspaceName"], "Shared");
    assert_eq!(body["root"], "c-orders");
    assert_eq!(body["rootName"], "Orders");
    let id = body["id"].as_str().unwrap().to_owned();
    let (key, _) = key_of(&server, &id).await;
    assert_eq!(
        collections(&key).await,
        json!([{ "id": "c-orders", "name": "Orders" }])
    );
    assert_eq!(items(&key).await, 1);
    push(
        &server,
        &key,
        vec![request_op("r-1", Some("c-orders"), "List")],
    )
    .await;
    push(
        &server,
        &key,
        vec![request_op("r-2", Some("c-billing"), "Pay")],
    )
    .await;
    assert_eq!(
        items(owner).await,
        3,
        "only the one in its collection is taken"
    );

    // The people of the workspace are told it has something there.
    let path = format!("/workspaces/{WORKSPACE}/people");
    let (_, people) = owner.get(&path).await;
    let service = people["people"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["id"] == id.as_str())
        .unwrap();
    assert_eq!(
        (&service["role"], &service["collections"]),
        (&json!(""), &json!(1))
    );

    // A new role replaces the old one, whole workspace or collection.
    let whole = json!({ "role": "viewer", "workspace": WORKSPACE });
    let (status, body) = owner
        .call("PATCH", &format!("/service-accounts/{id}"), whole)
        .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(
        (&body["role"], &body["root"]),
        (&json!("viewer"), &Value::Null)
    );
    assert_eq!(items(&key).await, 3);

    // A workspace role given beside the collection one is what the list has to show.
    let narrow = json!({ "role": "viewer", "workspace": WORKSPACE, "root": "c-orders" });
    owner
        .call("PATCH", &format!("/service-accounts/{id}"), narrow)
        .await;
    let (status, body) = owner
        .call(
            "PATCH",
            &format!("{path}/{id}"),
            json!({ "role": "editor" }),
        )
        .await;
    assert_eq!(status, 200, "{body}");
    let (_, list) = owner.get("/service-accounts").await;
    assert_eq!(
        (&list[0]["role"], &list[0]["root"]),
        (&json!("editor"), &Value::Null)
    );
}
#[tokio::test(flavor = "multi_thread")]
async fn reaching_a_private_workspace_through_a_service_account_is_marked() {
    let server = TestServer::start().await;
    let owner = &server.owner;
    confirmed(owner).await;
    let admin = member(&server, owner, "minh", "admin").await;
    push(&server, owner, vec![request_op("c-1", None, "Orders")]).await;
    // The workspace invites nobody, so the admin sees that it is there and nothing in it.
    assert_eq!(collections(&admin).await, json!([]));
    let new = json!({ "name": "CI", "role": "viewer", "workspace": WORKSPACE });
    let (status, body) = admin.call("POST", "/service-accounts", new).await;
    assert_eq!(status, 200, "{body}");
    let id = body["id"].as_str().unwrap().to_owned();
    let one = format!("/service-accounts/{id}");
    let role = json!({ "role": "editor", "workspace": WORKSPACE });
    let (status, body) = admin.call("PATCH", &one, role.clone()).await;
    assert_eq!(status, 200, "{body}");
    let keys = format!("{one}/keys");
    let (status, made) = admin.call("POST", &keys, json!({ "name": "x" })).await;
    assert_eq!(status, 200, "{made}");
    let rotate = format!("/keys/{}/rotate", made["key"]["id"].as_str().unwrap());
    let (status, body) = admin.call("POST", &rotate, json!({})).await;
    assert_eq!(status, 200, "{body}");

    let marks = async |act: &str| -> Value {
        let (_, lines) = owner.get(&format!("/audit?act={act}")).await;
        lines[0]["detail"]["takeover"].clone()
    };
    for act in [
        "service.create",
        "service.change",
        "key.create",
        "key.rotate",
    ] {
        assert_eq!(marks(act).await, true, "{act}");
    }
    // Someone who can read the workspace anyway takes nothing over.
    confirmed(owner).await;
    owner.call("PATCH", &one, role).await;
    owner.call("POST", &keys, json!({ "name": "y" })).await;
    for act in ["service.change", "key.create"] {
        assert_eq!(marks(act).await, false, "{act}");
    }
}
