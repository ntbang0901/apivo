//! Looking after a server from the app: the same calls its screens make, against a real server.

use std::{fs, path::Path, time::Duration};

use apivo_server::testing::{TestServer, WORKSPACE, two_factor_code};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::{
    support::Bench,
    sync::{link, sign_in},
};

async fn signed() -> (TestServer, Bench, String) {
    let server = TestServer::start().await;
    let owner = Bench::new().await;
    let id = sign_in(&owner, &server, &server.owner).await;
    (server, owner, id)
}

async fn confirm(bench: &Bench, id: &str, password: &str) {
    let params = json!({ "server": id, "password": password });
    bench.call("remote.confirm", params).await;
}

fn need_of(detail: &Option<Value>) -> &str {
    detail
        .as_ref()
        .and_then(|d| d["remote"].as_str())
        .unwrap_or("")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_sensitive_change_asks_for_the_password_and_then_goes_through() {
    let (server, owner, id) = signed().await;
    let account = owner.call("remote.account", json!({ "server": id })).await;
    assert_eq!(account["role"], "owner");
    assert_eq!(account["manages"], true);

    let new = json!({ "server": id, "login": "linh", "name": "Trần Linh", "role": "developer" });
    let asked = owner.fails("remote.addMember", new.clone()).await;
    assert_eq!(need_of(&asked.detail), "confirm", "{asked}");
    confirm(&owner, &id, &server.owner.password).await;
    let invite = owner.call("remote.addMember", new).await;
    assert!(invite["code"].as_str().unwrap().starts_with("s1p_"));
    assert!(
        invite["link"]
            .as_str()
            .unwrap()
            .starts_with("apivo://server?at=")
    );

    let members = owner.call("remote.members", json!({ "server": id })).await;
    let linh = members["people"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["login"] == "linh")
        .unwrap()
        .clone();
    assert_eq!(linh["joined"], false);

    let params =
        json!({ "server": id, "workspace": WORKSPACE, "member": linh["id"], "role": "editor" });
    owner.call("remote.setPerson", params).await;
    let params = json!({ "server": id, "workspace": WORKSPACE });
    let people = owner.call("remote.people", params).await;
    let row = people["people"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["login"] == "linh")
        .unwrap();
    assert_eq!(row["role"], "editor");

    let params = json!({ "server": id, "member": linh["id"], "active": false });
    owner.call("remote.changeMember", params).await;
    let overview = owner.call("remote.overview", json!({ "server": id })).await;
    assert_eq!(overview["turnedOff"], 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn keys_devices_and_the_audit_log_are_read_and_exported() {
    let (server, owner, id) = signed().await;
    confirm(&owner, &id, &server.owner.password).await;
    let params = json!({ "server": id, "name": "Orders, CI đơn hàng", "days": 30,
                         "limits": { "acts": "read", "workspace": WORKSPACE } });
    let made = owner.call("remote.newKey", params).await;
    let token = made["token"].as_str().unwrap().to_owned();
    assert!(token.starts_with("s1k_"));
    let list = owner
        .call("remote.keys", json!({ "server": id, "team": false }))
        .await;
    assert_eq!(list[0]["limits"]["acts"], "read");
    assert!(!list.to_string().contains(&token));
    let ci = server.owner.with(&token);
    assert_eq!(ci.get("/me").await.0, 200);

    let params = json!({ "server": id, "key": made["key"]["id"], "graceHours": 24 });
    let rotated = owner.call("remote.rotateKey", params).await;
    let next = server.owner.with(rotated["token"].as_str().unwrap());
    assert_eq!((ci.get("/me").await.0, next.get("/me").await.0), (200, 200));

    let params = json!({ "server": id, "ids": [], "all": true, "confirm": "yes" });
    owner.fails("remote.revokeKeys", params).await;
    let params = json!({ "server": id, "ids": [], "all": true, "confirm": "revoke" });
    assert_eq!(owner.call("remote.revokeKeys", params).await["revoked"], 2);
    assert_eq!(next.get("/me").await.0, 401);

    let sessions = owner.call("remote.sessions", json!({ "server": id })).await;
    assert!(
        sessions
            .as_array()
            .unwrap()
            .iter()
            .any(|one| one["current"] == true)
    );
    let ended = owner
        .call("remote.endOtherSessions", json!({ "server": id }))
        .await;
    assert_eq!(ended["revoked"], 1, "{ended}");

    let page = owner.call("remote.audit", json!({ "server": id })).await;
    let lines = page["lines"].as_array().unwrap();
    assert!(lines.iter().any(|line| line["act"] == "key.revoke"));
    assert!(page["next"].is_null());
    let filtered = owner
        .call(
            "remote.audit",
            json!({ "server": id, "filter": { "act": "key.create" } }),
        )
        .await;
    assert_eq!(filtered["lines"].as_array().unwrap().len(), 1);

    let csv = owner.dir().join("audit.csv");
    let params = json!({ "server": id, "path": csv, "format": "csv" });
    let done = owner.call("remote.exportAudit", params).await;
    let text = std::fs::read_to_string(&csv).unwrap();
    assert_eq!(
        text.trim_end().split("\r\n").count() as i64,
        done["rows"].as_i64().unwrap() + 1
    );
    assert!(text.contains("Orders, CI đơn hàng"), "{text}");
    assert!(!text.contains(&token));
    let json_file = owner.dir().join("audit.json");
    let params = json!({ "server": id, "path": json_file, "format": "json" });
    owner.call("remote.exportAudit", params).await;
    let read: Value = serde_json::from_slice(&std::fs::read(&json_file).unwrap()).unwrap();
    assert_eq!(
        read.as_array().unwrap().len() as i64,
        done["rows"].as_i64().unwrap()
    );

    let params = json!({ "server": id, "maxDays": 60 });
    assert_eq!(
        owner.call("remote.setKeyPolicy", params).await["maxDays"],
        60
    );
    let read = owner
        .call("remote.keyPolicy", json!({ "server": id }))
        .await;
    assert_eq!(read["maxDays"], 60);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_service_account_is_given_keys_of_its_own_and_taken_away_again() {
    let (server, owner, id) = signed().await;
    let new = json!({ "server": id, "name": "Orders CI", "role": "editor",
                      "workspace": WORKSPACE });
    let asked = owner.fails("remote.addService", new.clone()).await;
    assert_eq!(need_of(&asked.detail), "confirm", "{asked}");
    confirm(&owner, &id, &server.owner.password).await;
    let made = owner.call("remote.addService", new).await;
    assert_eq!(
        (&made["role"], &made["keys"]),
        (&json!("editor"), &json!(0))
    );

    let params = json!({ "server": id, "name": "pipeline", "service": made["id"],
                         "limits": {}, "days": 30 });
    let key = owner.call("remote.newKey", params).await;
    assert_eq!(key["key"]["accountName"], "Orders CI");
    let ci = server.owner.with(key["token"].as_str().unwrap());
    assert_eq!(ci.get("/me").await.0, 200);
    let of = json!({ "server": id, "service": made["id"] });
    let keys = owner.call("remote.serviceKeys", of.clone()).await;
    assert_eq!(keys[0]["name"], "pipeline");

    let params = json!({ "server": id, "service": made["id"], "active": false });
    let off = owner.call("remote.changeService", params).await;
    assert_eq!(off["active"], false);
    assert_eq!(ci.get("/me").await.0, 401);
    let params = json!({ "server": id, "service": made["id"], "active": true,
                         "name": "Billing CI", "role": "developer" });
    let back = owner.call("remote.changeService", params).await;
    assert_eq!(
        (&back["name"], &back["role"], &back["workspace"]),
        (&json!("Billing CI"), &json!("developer"), &Value::Null)
    );
    assert_eq!(ci.get("/me").await.0, 200);

    owner.call("remote.removeService", of).await;
    assert_eq!(ci.get("/me").await.0, 401);
    let left = owner.call("remote.services", json!({ "server": id })).await;
    assert_eq!(left, json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_service_account_is_kept_to_a_collection_picked_by_name() {
    let (server, owner, id) = signed().await;
    let workspace = json!({ "server": id, "workspace": WORKSPACE });
    assert_eq!(
        owner.call("remote.collections", workspace.clone()).await,
        json!([])
    );
    let (_, chain) = server
        .owner
        .get(&format!("/workspaces/{WORKSPACE}/chain"))
        .await;
    let orders = json!({ "id": "p-1", "epoch": chain.as_array().unwrap().last().unwrap()["id"],
        "ops": [{ "id": "c-orders", "kind": "collection",
                  "content": { "kind": "collection", "name": "Đơn hàng" },
                  "place": { "parent": null, "order": 1 } }] });
    let path = format!("/workspaces/{WORKSPACE}/push");
    let (status, body) = server.owner.call("POST", &path, orders).await;
    assert_eq!(status, 200, "{body}");
    let listed = owner.call("remote.collections", workspace).await;
    assert_eq!(listed, json!([{ "id": "c-orders", "name": "Đơn hàng" }]));

    confirm(&owner, &id, &server.owner.password).await;
    let new = json!({ "server": id, "name": "Orders CI", "role": "viewer",
                      "workspace": WORKSPACE, "root": "c-orders" });
    let made = owner.call("remote.addService", new).await;
    assert_eq!(made["rootName"], "Đơn hàng", "{made}");
    let params = json!({ "server": id, "service": made["id"], "role": "developer" });
    let whole = owner.call("remote.changeService", params).await;
    assert_eq!(whole["root"], Value::Null);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_reset_link_pasted_into_the_app_changes_the_password() {
    let (server, owner, id) = signed().await;
    let account = owner.call("remote.account", json!({ "server": id })).await;
    assert_eq!(
        (&account["sendsMail"], &account["email"]),
        (&json!(false), &Value::Null)
    );

    let other = Bench::new().await;
    let at = other
        .call("remote.peek", json!({ "text": link(&server) }))
        .await;
    let place = json!({ "server": at["server"], "address": at["address"], "pin": at["pin"] });
    assert_eq!(
        other.call("remote.sendsMail", place.clone()).await,
        json!(false)
    );
    let chosen = "chosen again from the pasted link";
    let mut asked = place;
    asked["password"] = json!(chosen);
    asked["link"] = json!("https://elsewhere.test/");
    let refused = other.fails("remote.resetPassword", asked.clone()).await;
    assert!(refused.message.contains("not a reset link"), "{refused}");
    // The host in the link is not where the code is sent.
    let code = server.reset_code(&server.owner.account).await;
    asked["link"] = json!(format!("https://elsewhere.test/reset?code={code}"));
    other.call("remote.resetPassword", asked).await;
    let mut person = server.owner.clone();
    person.password = chosen.into();
    sign_in(&other, &server, &person).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn two_factor_sign_in_is_turned_on_in_the_app_and_then_asked_for() {
    let (server, owner, id) = signed().await;
    let password = server.owner.password.clone();
    confirm(&owner, &id, &password).await;
    let setup = owner
        .call("remote.startTwoFactor", json!({ "server": id }))
        .await;
    let secret = setup["secret"].as_str().unwrap();
    // The picture is a square of dark and light, drawn by the app.
    let rows = setup["qr"].as_array().unwrap();
    assert!(rows.len() > 20);
    for row in rows {
        assert_eq!(row.as_str().unwrap().len(), rows.len());
    }
    let code = two_factor_code(secret, server.clock.now());
    let done = owner
        .call(
            "remote.confirmTwoFactor",
            json!({ "server": id, "code": code }),
        )
        .await;
    let recovery = done["codes"][0].clone();
    let account = owner.call("remote.account", json!({ "server": id })).await;
    assert_eq!(
        (&account["twoFactor"], &account["recoveryLeft"]),
        (&json!(true), &json!(10))
    );

    let other = Bench::new().await;
    let peeked = other
        .call("remote.peek", json!({ "text": link(&server) }))
        .await;
    let mut asked = json!({
        "server": peeked["server"], "address": peeked["address"], "pin": peeked["pin"],
        "login": server.owner.login, "password": password, "stay": true,
    });
    let refused = other.fails("remote.signIn", asked.clone()).await;
    let detail = refused.detail.unwrap();
    assert_eq!(
        (&detail["need"], &detail["wrong"]),
        (&json!("code"), &Value::Null)
    );
    asked["code"] = json!("AAAA-BBBB-CCCC-DDDD");
    let refused = other.fails("remote.signIn", asked.clone()).await;
    assert_eq!(refused.detail.unwrap()["wrong"], true);
    asked["code"] = recovery;
    other.call("remote.signIn", asked).await;

    let proof = json!({ "server": id, "password": password, "code": done["codes"][1] });
    owner.call("remote.disableTwoFactor", proof).await;
    let account = owner.call("remote.account", json!({ "server": id })).await;
    assert_eq!(account["twoFactor"], false);
}

#[tokio::test(flavor = "multi_thread")]
async fn guessing_a_password_is_told_to_wait_and_not_that_the_server_is_away() {
    let server = TestServer::start().await;
    let an = Bench::new().await;
    let at = an
        .call("remote.peek", json!({ "text": link(&server) }))
        .await;
    let asked = json!({
        "server": at["server"], "address": at["address"], "pin": at["pin"],
        "login": server.owner.login, "password": "not the password at all", "stay": true,
    });
    // Hashing on a busy machine can outlast the first waits, so more tries than the five allowed.
    for _ in 0..12 {
        let refused = an.fails("remote.signIn", asked.clone()).await;
        if refused.message == "wrong username or password" {
            continue;
        }
        assert_eq!(need_of(&refused.detail), "later", "{refused}");
        assert!(
            refused.message.starts_with("too many tries; wait "),
            "{refused}"
        );
        return;
    }
    panic!("never told to wait");
}

/// Does what the browser does with the page the app asks it to open.
async fn browse(server: &TestServer, page: &str) {
    let page = url::Url::parse(page).unwrap();
    let mut form: Vec<(String, String)> = page.query_pairs().into_owned().collect();
    form.push(("login".into(), server.owner.login.clone()));
    form.push(("password".into(), server.owner.password.clone()));
    let body = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(&form)
        .finish();
    let headers = [("content-type", "application/x-www-form-urlencoded")];
    let client = server.anonymous().client;
    let reply = client
        .send("POST", "/sign-in", &headers, body.into_bytes())
        .await
        .unwrap();
    assert_eq!(reply.status, 303);
    let back = url::Url::parse(reply.headers["location"].to_str().unwrap()).unwrap();
    let local = format!("127.0.0.1:{}", back.port().unwrap());
    let mut stream = tokio::net::TcpStream::connect(&local).await.unwrap();
    let request = format!("GET /?{} HTTP/1.1\r\n\r\n", back.query().unwrap());
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_the_machine_trusts_is_signed_in_to_in_the_browser() {
    let (server, authority) = TestServer::start_trusted().await;
    let an = Bench::new().await;
    let mut settings = an.call("settings.get", json!({})).await;
    settings["caFiles"] = json!([authority.file()]);
    an.call("settings.set", json!({ "settings": settings }))
        .await;
    let address = format!("https://{}", server.address);
    let peeked = an.call("remote.peek", json!({ "text": address })).await;
    assert_eq!(peeked["browser"], true, "{peeked}");
    let asked = json!({ "server": peeked["server"], "address": peeked["address"] });

    let page = an.call("remote.browserStart", asked.clone()).await;
    let given_up = json!({ "id": page["id"] });
    an.call("remote.browserCancel", given_up.clone()).await;
    let error = an.fails("remote.browserWait", given_up).await;
    assert!(error.message.contains("cancelled"), "{error}");

    let page = an.call("remote.browserStart", asked).await;
    let waiting = an.call("remote.browserWait", json!({ "id": page["id"] }));
    let (signed, ()) = tokio::join!(waiting, browse(&server, page["url"].as_str().unwrap()));
    assert_eq!(signed["account"]["login"], "an", "{signed}");
    assert_eq!(signed["pin"], Value::Null);
    let account = an
        .call("remote.account", json!({ "server": signed["id"] }))
        .await;
    assert_eq!(account["role"], "owner");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_known_by_fingerprint_is_never_sent_to_the_browser() {
    let server = TestServer::start().await;
    let an = Bench::new().await;
    let link = format!(
        "apivo://server?at=https://{}&cert={}",
        server.address, server.pin
    );
    let peeked = an.call("remote.peek", json!({ "text": link })).await;
    assert_eq!(peeked["browser"], false, "{peeked}");
    let asked = json!({ "server": peeked["server"], "address": peeked["address"] });
    an.fails("remote.browserStart", asked).await;
}

fn bytes_under(dir: &Path) -> Vec<u8> {
    let mut all = vec![];
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        match path.is_dir() {
            true => all.extend(bytes_under(&path)),
            false => all.extend(fs::read(&path).unwrap()),
        }
        all.push(b'\n');
    }
    all
}

#[tokio::test(flavor = "multi_thread")]
async fn what_opens_a_server_is_not_left_on_this_machine_or_told_to_its_windows() {
    let (server, owner, id) = signed().await;
    let mut events = owner.app.events();
    let password = server.owner.password.clone();
    confirm(&owner, &id, &password).await;
    let made = owner
        .call(
            "remote.newKey",
            json!({ "server": id, "name": "pipeline", "limits": {}, "days": 30 }),
        )
        .await;
    let rotated = owner
        .call(
            "remote.rotateKey",
            json!({ "server": id, "key": made["key"]["id"], "graceHours": 24 }),
        )
        .await;
    let member = json!({ "server": id, "login": "linh", "name": "Linh", "role": "developer" });
    let invite = owner.call("remote.addMember", member).await;
    let setup = owner
        .call("remote.startTwoFactor", json!({ "server": id }))
        .await;
    let code = two_factor_code(setup["secret"].as_str().unwrap(), server.clock.now());
    let codes = owner
        .call(
            "remote.confirmTwoFactor",
            json!({ "server": id, "code": code }),
        )
        .await;

    let kept = bytes_under(&owner.dir());
    let mut told = String::new();
    let pause = Duration::from_millis(200);
    while let Ok(Some(event)) = tokio::time::timeout(pause, events.next()).await {
        told += &serde_json::to_string(&event.event).unwrap();
    }
    let secrets = [
        &json!(password),
        &made["token"],
        &rotated["token"],
        &invite["code"],
        &setup["secret"],
        &codes["codes"][0],
    ];
    for secret in secrets {
        let secret = secret.as_str().unwrap();
        let on_disk = kept
            .windows(secret.len())
            .any(|part| part == secret.as_bytes());
        assert!(!on_disk, "on disk: {secret}");
        assert!(!told.contains(secret), "in an event: {secret}");
    }
    // The sign-in itself is kept, sealed: every token of the server starts the same way.
    assert!(
        !kept.windows(4).any(|part| part == b"s1s_"),
        "a session in the clear"
    );
    let address = server.address.to_string();
    assert!(
        kept.windows(address.len())
            .any(|part| part == address.as_bytes()),
        "the search finds what is there"
    );
}
