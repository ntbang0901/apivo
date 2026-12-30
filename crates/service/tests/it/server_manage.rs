//! Looking after a server from the app: the same calls its screens make, against a real server.

use apivo_server::testing::{TestServer, WORKSPACE};
use serde_json::{Value, json};

use crate::{support::Bench, sync::sign_in};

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
