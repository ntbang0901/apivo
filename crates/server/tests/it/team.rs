//! Managing the people of a server from the app: who may do what to whom, and what a person loses
//! when turned off.

use apivo_server::testing::{Person, TestServer, WORKSPACE};
use serde_json::{Value, json};

use crate::support::{confirmed, key};

const PASSWORD: &str = "a password of their own, long";

/// Someone with the given team role, signed in and with the password just confirmed.
pub async fn member(server: &TestServer, owner: &Person, login: &str, role: &str) -> Person {
    let new = json!({ "login": login, "name": login, "role": role });
    let (status, invite) = owner.call("POST", "/members", new).await;
    assert_eq!(status, 200, "{invite}");
    let chosen = json!({ "token": invite["code"], "password": PASSWORD, "login": login });
    let (status, body) = server
        .anonymous()
        .call("POST", "/password/reset", chosen)
        .await;
    assert_eq!(status, 200, "{body}");
    let asked = json!({ "login": login, "password": PASSWORD, "stay": true });
    let (status, body) = server.anonymous().call("POST", "/login", asked).await;
    assert_eq!(status, 200, "{body}");
    let mut person = server.anonymous().with(body["token"].as_str().unwrap());
    person.login = login.into();
    person.account = body["me"]["account"]["id"].as_str().unwrap().into();
    person.password = PASSWORD.into();
    confirmed(&person).await;
    person
}

async fn listed(who: &Person) -> Value {
    let (status, body) = who.get("/members").await;
    assert_eq!(status, 200, "{body}");
    body
}

fn row<'a>(list: &'a Value, login: &str) -> &'a Value {
    list["people"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["login"] == login)
        .unwrap_or_else(|| panic!("no {login} in {list}"))
}

async fn patch(who: &Person, of: &Person, change: Value) -> u16 {
    who.call("PATCH", &format!("/members/{}", of.account), change)
        .await
        .0
}

async fn code(who: &Person, of: &Person) -> u16 {
    who.call("POST", &format!("/members/{}/code", of.account), json!({}))
        .await
        .0
}

#[tokio::test(flavor = "multi_thread")]
async fn each_role_manages_only_those_not_above_it() {
    let server = TestServer::start().await;
    let owner = server.owner.clone();
    confirmed(&owner).await;
    let lead = member(&server, &owner, "lead", "teamManager").await;
    let admin = member(&server, &owner, "admin", "admin").await;
    let dev = member(&server, &owner, "dev", "developer").await;

    let (status, _) = dev.get("/members").await;
    assert_eq!(status, 403);
    assert_eq!(dev.get("/overview").await.0, 403);
    assert_eq!(patch(&dev, &admin, json!({ "active": false })).await, 403);

    let seen = listed(&admin).await;
    assert_eq!(seen["canAdd"], json!(["developer", "admin"]));
    assert_eq!(row(&seen, "an")["role"], "owner");
    assert_eq!(row(&seen, "an")["canTurnOff"], false);
    assert_eq!(row(&seen, "lead")["canGive"], json!([]));
    assert_eq!(row(&seen, "admin")["you"], true);
    // A password code would let the admin sign in as someone who reads what they cannot.
    assert_eq!(row(&seen, "dev")["canReset"], false);
    assert_eq!(code(&admin, &dev).await, 403);
    for above in [&owner, &lead] {
        assert_eq!(patch(&admin, above, json!({ "active": false })).await, 403);
        assert_eq!(
            patch(&admin, above, json!({ "role": "developer" })).await,
            403
        );
        assert_eq!(code(&admin, above).await, 403);
    }
    let grab = json!({ "login": "two", "name": "two", "role": "teamManager" });
    assert_eq!(admin.call("POST", "/members", grab.clone()).await.0, 403);
    assert_eq!(
        patch(&admin, &dev, json!({ "role": "teamManager" })).await,
        403
    );
    assert_eq!(
        patch(&admin, &admin, json!({ "role": "developer" })).await,
        403
    );
    assert_eq!(patch(&admin, &admin, json!({ "active": false })).await, 403);
    assert_eq!(patch(&admin, &dev, json!({ "role": "admin" })).await, 200);

    assert_eq!(lead.call("POST", "/members", grab).await.0, 403);
    assert_eq!(patch(&lead, &owner, json!({ "active": false })).await, 403);
    assert_eq!(code(&lead, &dev).await, 200);
    assert_eq!(
        patch(&lead, &admin, json!({ "role": "developer" })).await,
        200
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn turning_someone_off_ends_their_keys_at_once_and_an_api_key_manages_nobody() {
    let server = TestServer::start().await;
    let owner = server.owner.clone();
    confirmed(&owner).await;
    let linh = member(&server, &owner, "linh", "developer").await;
    let (ci, _) = key(&linh, json!({})).await;
    assert_eq!(row(&listed(&owner).await, "linh")["online"], true);
    assert_eq!(patch(&owner, &linh, json!({ "active": false })).await, 200);
    assert_eq!(linh.get("/me").await.0, 401);
    assert_eq!(ci.get("/me").await.0, 401);
    let after = listed(&owner).await;
    assert_eq!(row(&after, "linh")["active"], false);
    assert_eq!(row(&after, "linh")["devices"], 0);
    assert_eq!(row(&after, "linh")["online"], false);
    assert_eq!(patch(&owner, &linh, json!({ "active": true })).await, 200);
    assert_eq!(ci.get("/me").await.0, 401, "revoked keys stay revoked");

    let (powerful, _) = key(&owner, json!({})).await;
    listed(&powerful).await;
    let new = json!({ "login": "spare", "role": "developer" });
    assert_eq!(powerful.call("POST", "/members", new).await.0, 403);
    assert_eq!(
        patch(&powerful, &linh, json!({ "active": false })).await,
        403
    );

    let (_, audit) = owner.get("/audit?limit=50").await;
    let offs: Vec<&Value> = audit
        .as_array()
        .unwrap()
        .iter()
        .filter(|line| line["act"] == "member.off")
        .collect();
    assert_eq!(offs.len(), 1);
    assert_eq!(offs[0]["actorName"], "An");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_role_on_a_workspace_opens_it_and_taking_it_away_closes_it() {
    let server = TestServer::start().await;
    let owner = server.owner.clone();
    confirmed(&owner).await;
    let linh = member(&server, &owner, "linh", "developer").await;
    let people = format!("/workspaces/{WORKSPACE}/people");
    let one = format!("{people}/{}", linh.account);
    let entry = format!("/workspaces/{WORKSPACE}");
    assert_eq!(linh.get(&entry).await.0, 404);
    assert_eq!(linh.get(&people).await.0, 404);

    let give = json!({ "role": "viewer" });
    let (status, body) = owner.call("PATCH", &one, give).await;
    assert_eq!(status, 200, "{body}");
    let (status, seen) = linh.get(&entry).await;
    assert_eq!(status, 200, "{seen}");
    assert_eq!(linh.get(&people).await.0, 403);
    let (_, listed) = owner.get(&people).await;
    assert_eq!(listed["audience"], "invited");
    let of = |login: &str| {
        let people = listed["people"].as_array().unwrap();
        people.iter().find(|one| one["login"] == login).unwrap()
    };
    assert_eq!(of("linh")["role"], "viewer");
    assert_eq!(of("linh")["everything"], false);
    assert_eq!(of("an")["everything"], true);
    assert_eq!(of("an")["role"], "admin");

    let (status, _) = owner.call("PATCH", &one, json!({ "role": "" })).await;
    assert_eq!(status, 200);
    assert_eq!(linh.get(&entry).await.0, 404);
    let (status, _) = owner.call("PATCH", &one, json!({ "role": "boss" })).await;
    assert_eq!(status, 400);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_overview_counts_people_workspaces_and_who_is_here() {
    let server = TestServer::start().await;
    let owner = server.owner.clone();
    confirmed(&owner).await;
    let new = json!({ "login": "waiting", "role": "developer" });
    assert_eq!(owner.call("POST", "/members", new).await.0, 200);
    let (status, seen) = owner.get("/overview").await;
    assert_eq!(status, 200, "{seen}");
    assert_eq!(seen["people"], 1);
    assert_eq!(seen["invited"], 1);
    assert_eq!(seen["online"][0]["name"], "An");
    assert_eq!(seen["workspaces"][0]["name"], "Shared");
    assert!(!seen["version"].as_str().unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn signing_in_counts_as_having_been_seen() {
    let server = TestServer::start().await;
    let owner = &server.owner;
    confirmed(owner).await;
    let new = json!({ "login": "linh", "name": "Linh", "role": "developer" });
    let (_, invite) = owner.call("POST", "/members", new).await;
    // A code that was only made says nothing about the person.
    assert_eq!(row(&listed(owner).await, "linh")["seen"], Value::Null);
    let chosen = json!({ "token": invite["code"], "password": PASSWORD, "login": "linh" });
    server
        .anonymous()
        .call("POST", "/password/reset", chosen)
        .await;
    let asked = json!({ "login": "linh", "password": PASSWORD, "stay": true });
    let (status, body) = server.anonymous().call("POST", "/login", asked).await;
    assert_eq!(status, 200, "{body}");
    assert!(row(&listed(owner).await, "linh")["seen"].is_i64());
}
