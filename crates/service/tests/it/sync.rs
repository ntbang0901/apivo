//! Two apps working on one workspace through a real server.

use std::{
    fs,
    sync::{Arc, Mutex},
    time::Duration,
};

use apivo_server::{
    config::TlsMode,
    testing::{Person, TestServer, WORKSPACE},
};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::{
    agents::{User, call},
    support::{
        Bench,
        cutting_proxy::{CuttingProxy, Way},
        heard, request, secure,
    },
};

pub(crate) fn link(server: &TestServer) -> String {
    format!(
        "apivo://server?at=https://{}&cert={}",
        server.address, server.pin
    )
}

/// Signs this app in to the server and returns the server ID.
pub(crate) async fn sign_in(bench: &Bench, server: &TestServer, who: &Person) -> String {
    let peeked = bench
        .call("remote.peek", json!({ "text": link(server) }))
        .await;
    assert_eq!(peeked["unconfirmed"], false);
    let signed = bench
        .call(
            "remote.signIn",
            json!({ "server": peeked["server"], "address": peeked["address"], "pin": peeked["pin"], "login": who.login,
                    "password": who.password, "stay": true }),
        )
        .await;
    signed["id"].as_str().unwrap().into()
}

/// A collection with two requests.
pub(crate) async fn shop(bench: &Bench) -> (String, String, String) {
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Cửa hàng 📚" }))
        .await;
    let first = bench
        .add(Some(&shop), request("Một", "https://a.test/1"))
        .await;
    let second = bench
        .add(Some(&shop), request("Hai", "https://a.test/2"))
        .await;
    (shop, first, second)
}

/// The second machine: a new workspace downloaded from the server.
pub(crate) struct Second {
    pub(crate) bench: Bench,
}

pub(crate) async fn pair(server: &TestServer) -> (Bench, Second, String) {
    pair_with(server, &server.owner).await
}

/// The second machine signs in as `other`.
pub(crate) async fn pair_with(server: &TestServer, other: &Person) -> (Bench, Second, String) {
    let first = Bench::new().await;
    let id = sign_in(&first, server, &server.owner).await;
    shop(&first).await;
    let state = first.call("sync.connect", json!({ "server": id })).await;
    // The background task may be in a round of its own by now.
    let is_well = ["idle", "working"].contains(&state["phase"].as_str().unwrap());
    assert!(is_well, "{state}");
    let shared = kho(&first, &id).await;
    if other.account != server.owner.account {
        let (account, place) = (other.account.clone(), shared.as_str().unwrap().to_owned());
        server
            .write(move |tx| {
                tx.db.execute(
                    "INSERT INTO role_grant (holder, scope, place, role, owner, at)
                     VALUES (?1, 'workspace', ?2, 'editor', ?1, ?3)",
                    rusqlite::params![account, place, tx.now],
                )?;
                Ok(())
            })
            .await;
    }

    let mut bench = Bench::new().await;
    let server_id = sign_in(&bench, server, other).await;
    let path = bench.dir().join("tai-ve");
    bench
        .call(
            "sync.checkout",
            json!({ "server": server_id, "workspace": shared, "path": path }),
        )
        .await;
    let opened = bench
        .app
        .call(None, "workspace.open", json!({ "path": path }))
        .await
        .unwrap();
    bench.workspace = opened["id"].as_str().unwrap().into();
    (first, Second { bench }, id)
}

/// The server ID of the workspace the app under test has open.
async fn kho(bench: &Bench, server: &str) -> Value {
    let spaces = bench
        .call("remote.workspaces", json!({ "server": server }))
        .await;
    let found = spaces
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["name"] == "Kho");
    found.unwrap_or_else(|| panic!("{spaces}"))["id"].clone()
}

pub(crate) async fn sync(bench: &Bench) -> Value {
    bench.call("sync.now", json!({})).await
}

/// Sends only when the test says, so the order of the two machines does not depend on speed.
pub(crate) async fn by_hand(bench: &Bench) {
    bench
        .call("sync.setMode", json!({ "mode": "manual" }))
        .await;
    // Waits for a background round that may be running.
    sync(bench).await;
}

pub(crate) async fn item(bench: &Bench, id: &str) -> Value {
    bench.call("item.read", json!({ "id": id })).await
}

pub(crate) async fn find(bench: &Bench, name: &str) -> String {
    let tree = bench.call("workspace.tree", json!({})).await;
    let nodes = tree["nodes"].as_object().unwrap();
    let found = nodes.values().find(|node| node["name"] == name);
    found.unwrap_or_else(|| panic!("không có {name}: {tree}"))["id"]
        .as_str()
        .unwrap()
        .into()
}

pub(crate) async fn set(bench: &Bench, id: &str, change: Value) {
    let read = item(bench, id).await;
    let mut doc = read["doc"].clone();
    for (key, value) in change.as_object().unwrap() {
        doc[key] = value.clone();
    }
    let save = json!({ "id": id, "doc": doc, "revision": read["revision"] });
    bench.call("item.save", save).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_one_machine_changes_the_other_receives() {
    let server = TestServer::start().await;
    let (an, binh, _) = pair(&server).await;
    let binh = binh.bench;
    let url = |doc: &Value| doc["doc"]["url"].clone();
    let one = find(&binh, "Một").await;
    assert_eq!(url(&item(&binh, &one).await), "https://a.test/1");

    set(&an, &one, json!({ "url": "https://a.test/moi" })).await;
    let state = sync(&an).await;
    assert_eq!(
        (&state["pending"], &state["phase"]),
        (&json!(0), &json!("idle")),
        "{state}"
    );
    sync(&binh).await;
    assert_eq!(url(&item(&binh, &one).await), "https://a.test/moi");

    // Two different headers edited before sending: merge both without asking.
    set(
        &an,
        &one,
        json!({ "headers": [{ "name": "X-An", "value": "1" }] }),
    )
    .await;
    set(&binh, &one, json!({ "description": "ghi chú của Bình" })).await;
    sync(&an).await;
    let state = sync(&binh).await;
    sync(&an).await;
    assert_eq!(state["questions"], 0);
    for bench in [&an, &binh] {
        let doc = item(bench, &one).await["doc"].clone();
        assert_eq!(doc["headers"][0]["name"], "X-An");
        assert_eq!(doc["description"], "ghi chú của Bình");
    }

    // Deleted here, the other machine moves it to the trash with who deleted it.
    let two = find(&an, "Hai").await;
    an.call("item.remove", json!({ "ids": [two] })).await;
    sync(&an).await;
    sync(&binh).await;
    let trash = binh.call("trash.list", json!({})).await;
    assert_eq!(
        trash[0]["reason"],
        json!({ "why": "remote", "by": "An" }),
        "{trash}"
    );
    let log = binh.call("sync.log", json!({})).await;
    assert!(
        log.as_array()
            .unwrap()
            .iter()
            .any(|row| row["what"] == "removed"),
        "{log}"
    );
}

/// Both machines edit the address of request "Một".
pub(crate) async fn clash(an: &Bench, binh: &Bench, round: u32) -> String {
    let one = find(an, "Một").await;
    set(
        an,
        &one,
        json!({ "url": format!("https://an.test/{round}") }),
    )
    .await;
    set(
        binh,
        &one,
        json!({ "url": format!("https://binh.test/{round}") }),
    )
    .await;
    sync(an).await;
    let state = sync(binh).await;
    assert_eq!(state["questions"], 1, "{state}");
    assert_eq!(state["asking"], json!([one]));
    sync(an).await;
    one
}

pub(crate) async fn asked(bench: &Bench) -> Value {
    let list = bench
        .call("sync.questions", json!({ "reveal": false }))
        .await;
    assert_eq!(list.as_array().unwrap().len(), 1, "{list}");
    list[0].clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_clash_is_asked_everywhere_and_answered_once() {
    let server = TestServer::start().await;
    let (an, binh, _) = pair(&server).await;
    let binh = binh.bench;
    for bench in [&an, &binh] {
        by_hand(bench).await;
    }
    let url = async |bench: &Bench, id: &str| item(bench, id).await["doc"]["url"].clone();

    // Keep the version in use, then undo: the conflict reopens.
    let one = clash(&an, &binh, 1).await;
    let question = asked(&an).await;
    assert_eq!(question["fields"], json!(["url"]));
    assert!(
        question["current"]
            .as_str()
            .unwrap()
            .contains("binh.test/1"),
        "{question}"
    );
    assert!(
        question["other"].as_str().unwrap().contains("an.test/1"),
        "{question}"
    );
    let answered = an
        .call(
            "sync.answer",
            json!({ "question": question["id"], "take": "theirs" }),
        )
        .await;
    assert_eq!(url(&an, &one).await, "https://an.test/1");
    an.call("sync.undoAnswer", json!({ "undo": answered["undo"] }))
        .await;
    assert_eq!(url(&an, &one).await, "https://binh.test/1");
    assert_eq!(asked(&an).await["id"], question["id"]);

    // Answering on one machine settles it for all.
    an.call(
        "sync.answer",
        json!({ "question": question["id"], "take": "mine" }),
    )
    .await;
    sync(&an).await;
    let state = sync(&binh).await;
    assert_eq!(state["questions"], 0, "{state}");
    assert_eq!(url(&binh, &one).await, "https://binh.test/1");

    // Take the other version.
    clash(&an, &binh, 2).await;
    let question = asked(&binh).await;
    binh.call(
        "sync.answer",
        json!({ "question": question["id"], "take": "theirs" }),
    )
    .await;
    sync(&binh).await;
    sync(&an).await;
    assert_eq!(url(&an, &one).await, "https://an.test/2");

    // Merge by hand, keeping a key the app does not know.
    clash(&an, &binh, 3).await;
    let question = asked(&an).await;
    let text = question["current"]
        .as_str()
        .unwrap()
        .replace("binh.test/3", "ghep.test/3")
        + "x-nhom: 7\n";
    let merged = json!({ "question": question["id"], "take": "merged", "text": text });
    an.call("sync.answer", merged).await;
    sync(&an).await;
    sync(&binh).await;
    assert_eq!(url(&binh, &one).await, "https://ghep.test/3");
    assert!(downloaded(&binh).contains("x-nhom: 7"));

    // Keep both: the other becomes a new request right after.
    clash(&an, &binh, 4).await;
    let question = asked(&binh).await;
    let answered = binh
        .call(
            "sync.answer",
            json!({ "question": question["id"], "take": "both" }),
        )
        .await;
    let added = answered["added"].as_str().unwrap().to_owned();
    sync(&binh).await;
    sync(&an).await;
    let copy = item(&an, &added).await["doc"].clone();
    assert_eq!(copy["name"], "Một (An's copy)");
    assert_eq!(copy["url"], "https://an.test/4");
    assert_eq!(url(&an, &one).await, "https://binh.test/4");
}

#[tokio::test(flavor = "multi_thread")]
async fn each_column_says_whose_version_it_is() {
    let server = TestServer::start().await;
    let linh = server.person("Linh", Some("editor")).await;
    let (an, binh, _) = pair_with(&server, &linh).await;
    let binh = binh.bench;
    for bench in [&an, &binh] {
        by_hand(bench).await;
    }
    let one = clash(&an, &binh, 1).await;
    let person = |name: &str| json!({ "who": "person", "name": name });
    let you = json!({ "who": "you" });

    // Linh merged later, so the version in use is Linh's and the other An's.
    let at_binh = asked(&binh).await;
    assert_eq!(at_binh["currentBy"], you, "{at_binh}");
    assert_eq!(at_binh["otherBy"], person("An"), "{at_binh}");
    assert!(at_binh["currentAt"].as_i64().unwrap() > 0, "{at_binh}");

    // On An's machine the version in use is Linh's. The other is the text this machine just had,
    // not Linh's.
    let at_an = asked(&an).await;
    assert_eq!(at_an["currentBy"], person("Linh"), "{at_an}");
    assert_eq!(at_an["otherBy"], json!({ "who": "had" }), "{at_an}");

    let answered = an
        .call(
            "sync.answer",
            json!({ "question": at_an["id"], "take": "both" }),
        )
        .await;
    let added = answered["added"].as_str().unwrap();
    assert_eq!(item(&an, added).await["doc"]["name"], "Một (other copy)");
    assert_eq!(item(&an, &one).await["doc"]["url"], "https://binh.test/1");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_token_typed_by_hand_is_covered_in_both_versions_until_asked_for() {
    let server = TestServer::start().await;
    let (an, binh, _) = pair(&server).await;
    let binh = binh.bench;
    for bench in [&an, &binh] {
        by_hand(bench).await;
    }
    let one = find(&an, "Một").await;
    for (bench, who) in [(&an, "an"), (&binh, "binh")] {
        let header =
            json!([{ "name": "Authorization", "value": format!("Bearer {who}-khoa-thu") }]);
        set(bench, &one, json!({ "headers": header })).await;
    }
    sync(&an).await;
    sync(&binh).await;

    let hidden = asked(&binh).await;
    for side in ["current", "other"] {
        assert!(
            !hidden[side].as_str().unwrap().contains("khoa-thu"),
            "{hidden}"
        );
    }
    assert_eq!(hidden["hidden"], true);
    let shown = binh.call("sync.questions", json!({ "reveal": true })).await;
    assert_eq!(shown[0]["hidden"], true, "phải còn che lại được");
    assert!(
        shown[0]["current"]
            .as_str()
            .unwrap()
            .contains("binh-khoa-thu")
    );
    assert!(shown[0]["other"].as_str().unwrap().contains("an-khoa-thu"));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_agent_reads_a_conflict_with_secrets_covered() {
    let server = TestServer::start().await;
    let (an, binh, _) = pair(&server).await;
    let binh = binh.bench;
    for bench in [&an, &binh] {
        by_hand(bench).await;
    }
    let one = find(&an, "Một").await;
    for (bench, who) in [(&an, "an"), (&binh, "binh")] {
        let header =
            json!([{ "name": "Authorization", "value": format!("Bearer {who}-khoa-thu") }]);
        set(bench, &one, json!({ "headers": header })).await;
    }
    sync(&an).await;
    sync(&binh).await;
    let question = asked(&binh).await;
    let _user = User::agreeing(&binh);

    let id = format!("conflict:{}", question["id"].as_str().unwrap());
    let mut asking = call(&binh, "s1", "read_result", json!({ "id": id }));
    asking.workspace = Some(binh.dir().join("tai-ve").display().to_string());
    let told = binh.app.call_tool(asking, None, None).await.text;
    assert!(told.contains("the other version"), "{told}");
    assert!(told.contains("<server-data"), "{told}");
    assert!(!told.contains("khoa-thu"), "{told}");
}

/// A `CONNECT` proxy like a company's, remembering what it was asked to reach.
async fn company_proxy() -> (u16, Arc<Mutex<Vec<String>>>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let asked = Arc::new(Mutex::new(vec![]));
    let seen = asked.clone();
    tokio::spawn(async move {
        while let Ok((mut app, _)) = listener.accept().await {
            let seen = seen.clone();
            tokio::spawn(async move {
                let mut head = vec![];
                while !head.ends_with(b"\r\n\r\n") {
                    head.push(app.read_u8().await.ok()?);
                }
                let line = String::from_utf8_lossy(&head);
                let target = line.strip_prefix("CONNECT ")?.split(' ').next()?.to_owned();
                seen.lock().unwrap().push(target.clone());
                let mut server = tokio::net::TcpStream::connect(target).await.ok()?;
                app.write_all(b"HTTP/1.1 200 OK\r\n\r\n").await.ok()?;
                tokio::io::copy_bidirectional(&mut app, &mut server)
                    .await
                    .ok()
            });
        }
    });
    (port, asked)
}

#[tokio::test(flavor = "multi_thread")]
async fn the_server_is_reached_through_the_proxy_set_in_the_app() {
    let server = TestServer::start().await;
    let (port, asked) = company_proxy().await;
    let an = Bench::new().await;
    let mut settings = an.call("settings.get", json!({})).await;
    settings["proxy"] =
        json!({ "mode": "custom", "kind": "http", "host": "127.0.0.1", "port": port });
    an.call("settings.set", json!({ "settings": settings }))
        .await;
    let id = sign_in(&an, &server, &server.owner).await;
    shop(&an).await;
    let state = an.call("sync.connect", json!({ "server": id })).await;
    assert_eq!(state["phase"], "idle", "{state}");
    let asked = asked.lock().unwrap();
    assert!(
        !asked.is_empty() && asked.iter().all(|to| *to == server.address.to_string()),
        "{asked:?}"
    );
}

/// The server uses a certificate signed by the company CA: adding the CA in settings is enough,
/// with no fingerprint check and no pinning.
#[tokio::test(flavor = "multi_thread")]
async fn a_company_certificate_authority_set_in_the_app_is_enough() {
    let dir = tempfile::tempdir().unwrap();
    let pki = secure::company(dir.path());
    let server = TestServer::start_with(
        |config| {
            config.tls = TlsMode::Files;
            config.certificate = Some(pki.certificate.clone());
            config.key = Some(pki.key.clone());
        },
        false,
    )
    .await;
    let an = Bench::new().await;
    let address = format!("https://{}", server.address);
    let peeked = an.call("remote.peek", json!({ "text": address })).await;
    assert_eq!(peeked["unconfirmed"], true, "{peeked}");

    let mut settings = an.call("settings.get", json!({})).await;
    settings["caFiles"] = json!([pki.ca]);
    an.call("settings.set", json!({ "settings": settings }))
        .await;
    let peeked = an.call("remote.peek", json!({ "text": address })).await;
    assert_eq!(
        (&peeked["unconfirmed"], &peeked["pin"]),
        (&json!(false), &Value::Null),
        "{peeked}"
    );
    let who = &server.owner;
    let signed = an
        .call(
            "remote.signIn",
            json!({ "server": peeked["server"], "address": peeked["address"], "pin": null, "login": who.login,
                    "password": who.password, "stay": true }),
        )
        .await;
    shop(&an).await;
    let state = an
        .call("sync.connect", json!({ "server": signed["id"] }))
        .await;
    assert_eq!(state["phase"], "idle", "{state}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_wrong_password_is_said_in_the_language_of_the_app() {
    let server = TestServer::start().await;
    let an = Bench::new().await;
    let peeked = an
        .call("remote.peek", json!({ "text": link(&server) }))
        .await;
    let failed = an
        .fails(
            "remote.signIn",
            json!({ "server": peeked["server"], "address": peeked["address"], "pin": peeked["pin"], "login": server.owner.login,
                    "password": "khong-phai-cai-nay", "stay": true }),
        )
        .await;
    assert_eq!(failed.message, "wrong username or password");
    assert_eq!(an.call("remote.list", json!({})).await, json!([]));
}

/// The server changed address: signing in with the new invite link moves connected workspaces, with
/// no reconnect.
#[tokio::test(flavor = "multi_thread")]
async fn signing_in_at_a_new_address_keeps_the_workspace_linked() {
    let server = TestServer::start().await;
    let (an, binh, id) = pair(&server).await;
    let binh = binh.bench;
    let moved = CuttingProxy::start(server.address).await;
    let invite = format!(
        "apivo://server?at=https://{}&cert={}",
        moved.address, server.pin
    );
    let peeked = an.call("remote.peek", json!({ "text": invite })).await;
    assert_eq!(peeked["known"], "127.0.0.1", "{peeked}");
    let signed = an
        .call(
            "remote.signIn",
            json!({ "server": peeked["server"], "address": peeked["address"], "pin": peeked["pin"],
                    "login": server.owner.login, "password": server.owner.password, "stay": true }),
        )
        .await;
    assert_eq!(signed["id"], id.as_str(), "{signed}");
    assert_eq!(signed["address"], format!("https://{}/", moved.address));
    // The old route cannot be tested once cut, so count bytes on the new one.
    moved.cut_after(Way::Up, 0);
    let one = find(&an, "Một").await;
    set(&an, &one, json!({ "url": "https://a.test/dia-chi-moi" })).await;
    let state = sync(&an).await;
    assert_eq!(state["phase"], "offline", "{state}");
    moved.heal();
    let state = sync(&an).await;
    assert_eq!(state["phase"], "idle", "{state}");
    sync(&binh).await;
    assert_eq!(
        item(&binh, &one).await["doc"]["url"],
        "https://a.test/dia-chi-moi"
    );
}

/// A server that names itself only after the password is typed must not take over the workspaces of
/// another one: nobody was warned that they would move.
#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_changes_its_name_after_being_looked_at_takes_nothing_over() {
    let server = TestServer::start().await;
    let (an, _binh, id) = pair(&server).await;
    let mut other = TestServer::start().await;
    let peeked = an
        .call("remote.peek", json!({ "text": link(&other) }))
        .await;
    assert_eq!(peeked["moved"], Value::Null, "{peeked}");

    let taken = id.clone();
    other
        .write(move |tx| {
            tx.db.execute("UPDATE meta SET server = ?1", [&taken])?;
            Ok(())
        })
        .await;
    other.restart().await;
    let failed = an
        .fails(
            "remote.signIn",
            json!({ "server": peeked["server"], "address": peeked["address"], "pin": peeked["pin"],
                    "login": other.owner.login, "password": other.owner.password, "stay": true }),
        )
        .await;
    assert!(failed.message.contains("another server"), "{failed:?}");
    let known = an.call("remote.list", json!({})).await;
    assert_eq!(known.as_array().unwrap().len(), 1, "{known}");
    assert_eq!(known[0]["address"], format!("https://{}/", server.address));
    assert_eq!(sync(&an).await["phase"], "idle");
}

/// This machine restores what the other just deleted: it returns everywhere as the same item.
#[tokio::test(flavor = "multi_thread")]
async fn restoring_what_another_machine_removed_brings_it_back_everywhere() {
    let server = TestServer::start().await;
    let (an, binh, _) = pair(&server).await;
    let binh = binh.bench;
    for bench in [&an, &binh] {
        by_hand(bench).await;
    }
    let two = find(&an, "Hai").await;
    an.call("item.remove", json!({ "ids": [two] })).await;
    sync(&an).await;
    sync(&binh).await;
    let trash = binh.call("trash.list", json!({})).await;
    assert_eq!(trash[0]["item"], two.as_str(), "{trash}");
    binh.call("trash.restore", json!({ "id": trash[0]["id"] }))
        .await;
    let state = sync(&binh).await;
    assert_eq!(
        (&state["pending"], &state["held"]),
        (&json!(0), &json!(0)),
        "{state}"
    );
    sync(&an).await;
    assert_eq!(item(&an, &two).await["doc"]["url"], "https://a.test/2");
    assert_eq!(item(&binh, &two).await["doc"]["url"], "https://a.test/2");
}

/// The server owner revokes the key: the app says signed out, keeps everything, and sends on after
/// signing in again.
#[tokio::test(flavor = "multi_thread")]
async fn a_key_taken_back_on_the_server_keeps_everything_until_signing_in_again() {
    let server = TestServer::start().await;
    let (an, binh, _) = pair(&server).await;
    let binh = binh.bench;
    by_hand(&an).await;
    let account = server.owner.account.clone();
    server
        .write(move |tx| {
            tx.db
                .execute("DELETE FROM credential WHERE account = ?1", [&account])?;
            Ok(())
        })
        .await;
    let one = find(&an, "Một").await;
    set(&an, &one, json!({ "url": "https://a.test/sau-khi-thu" })).await;
    let state = sync_fails(&an).await;
    assert_eq!(state["phase"], "signedOut", "{state}");
    assert_eq!(state["pending"], 1, "{state}");
    assert_eq!(
        item(&an, &one).await["doc"]["url"],
        "https://a.test/sau-khi-thu"
    );

    sign_in(&an, &server, &server.owner).await;
    sign_in(&binh, &server, &server.owner).await;
    sync(&an).await;
    sync(&binh).await;
    assert_eq!(
        item(&binh, &one).await["doc"]["url"],
        "https://a.test/sau-khi-thu"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn losing_the_whole_workspace_stops_and_keeps_every_file() {
    let server = TestServer::start().await;
    let linh = server.person("Linh", Some("editor")).await;
    let (_an, binh, _) = pair_with(&server, &linh).await;
    let binh = binh.bench;
    by_hand(&binh).await;
    let account = linh.account.clone();
    server
        .write(move |tx| {
            tx.db
                .execute("DELETE FROM role_grant WHERE holder = ?1", [&account])?;
            Ok(())
        })
        .await;
    let state = sync_fails(&binh).await;
    assert_eq!(
        (&state["phase"], &state["why"]),
        (&json!("stopped"), &json!("gone")),
        "{state}"
    );
    find(&binh, "Một").await;
    assert_eq!(binh.call("trash.list", json!({})).await, json!([]));
}

/// One member of the team sends items no app can write. The others keep syncing, with those waiting.
#[tokio::test(flavor = "multi_thread")]
async fn an_item_that_fits_nowhere_waits_and_the_rest_still_arrives() {
    let server = TestServer::start().await;
    let (an, binh, id) = pair(&server).await;
    let binh = binh.bench;
    let shop = find(&an, "Cửa hàng 📚").await;
    let folder = an
        .add(Some(&shop), json!({ "kind": "folder", "name": "Thư mục" }))
        .await;
    sync(&an).await;
    sync(&binh).await;

    let shared = kho(&an, &id).await;
    let base = format!("/workspaces/{}", shared.as_str().unwrap());
    let (_, chain) = server.owner.get(&format!("{base}/chain")).await;
    let epoch = &chain.as_array().unwrap().last().unwrap()["id"];
    let (_, versions) = server
        .owner
        .get(&format!("{base}/items/{folder}/versions"))
        .await;
    let seen = &versions[0]["seq"];
    let top = json!({ "parent": null, "order": 9 });
    let file = |path: &str| {
        json!({ "id": apivo_sync::file_id(path), "kind": "file", "place": top,
                "content": { "kind": "file", "name": path, "text": "x" } })
    };
    let long = format!("proto/{}.proto", "x".repeat(300));
    // A file cannot also be the folder of another one, and disks limit the length of a name.
    let [outer, inner, long] = ["proto/a.proto", "proto/a.proto/b.proto", &long].map(file);
    let pack = json!({ "id": "la", "epoch": epoch, "atomic": false, "questions": [], "ops": [
        outer, inner, long,
        { "id": "mock", "kind": "mock", "place": top,
          "content": { "kind": "mock", "name": "Sáu", "files": { "a.js": "", "A.js/b.js": "" } } },
        { "id": "twins", "kind": "mock", "place": top,
          "content": { "kind": "mock", "name": "Bảy", "files": { "a.js": "1", "A.js": "2" } } },
        { "id": "other-workspace", "kind": "workspace", "place": top,
          "content": { "kind": "workspace", "name": "Hai" } },
        { "id": "globals", "kind": "collection", "place": top,
          "content": { "kind": "collection", "name": "Ba" } },
        { "id": folder, "kind": "request", "baseContent": seen,
          "content": { "kind": "request", "name": "Bốn" } },
        { "id": "good", "kind": "collection", "place": top,
          "content": { "kind": "collection", "name": "Năm" } },
    ] });
    let (status, answer) = server
        .owner
        .call("POST", &format!("{base}/push"), pack)
        .await;
    assert_eq!(status, 200, "{answer}");
    for op in answer["ops"].as_array().unwrap() {
        assert!(op["done"].is_object(), "{answer}");
    }

    let state = sync(&binh).await;
    assert_eq!(
        (&state["phase"], &state["held"]),
        (&json!("idle"), &json!(8)),
        "{state}"
    );
    find(&binh, "Năm").await;
    assert_eq!(item(&binh, &folder).await["doc"]["name"], "Thư mục");
}

/// An item the server rejects is named while the rest still goes.
#[tokio::test(flavor = "multi_thread")]
async fn an_item_the_server_refuses_is_named_and_the_rest_still_goes() {
    let server = TestServer::start().await;
    let (an, binh, _) = pair(&server).await;
    let binh = binh.bench;
    by_hand(&an).await;
    let shop = find(&an, "Cửa hàng 📚").await;
    let mut huge = request("Quá lớn", "https://a.test");
    huge["description"] = "x".repeat(9 * 1024 * 1024).into();
    an.add(Some(&shop), huge).await;
    an.add(Some(&shop), request("Nhỏ", "https://a.test")).await;
    let state = sync(&an).await;
    assert_eq!(
        (&state["phase"], &state["held"]),
        (&json!("idle"), &json!(1)),
        "{state}"
    );
    assert_eq!(state["pending"], 0, "{state}");
    let held = an.call("sync.held", json!({})).await;
    assert_eq!(
        (&held[0]["name"], &held[0]["reason"]),
        (&json!("Quá lớn"), &json!("invalid")),
        "{held}"
    );
    sync(&binh).await;
    find(&binh, "Nhỏ").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_git_repository_only_syncs_when_asked_and_leaving_keeps_the_files() {
    let server = TestServer::start().await;
    let an = Bench::new().await;
    let id = sign_in(&an, &server, &server.owner).await;
    shop(&an).await;
    fs::create_dir(an.root().join(".git")).unwrap();
    let state = an.call("sync.connect", json!({ "server": id })).await;
    assert_eq!(
        (&state["mode"], &state["git"], &state["phase"]),
        (&json!("manual"), &json!(true), &json!("idle")),
        "{state}"
    );
    an.call("sync.disconnect", json!({})).await;
    assert_eq!(an.call("sync.state", json!({})).await["phase"], "off");
    find(&an, "Một").await;
    let shared = an.call("remote.workspaces", json!({ "server": id })).await;
    assert!(shared.to_string().contains("Kho"), "{shared}");

    let state = an
        .call(
            "sync.connect",
            json!({ "server": id, "workspace": kho(&an, &id).await }),
        )
        .await;
    assert_eq!(state["questions"], 0, "{state}");
    an.call("remote.forget", json!({ "server": id })).await;
    assert_eq!(an.call("sync.state", json!({})).await["phase"], "off");
    assert_eq!(an.call("remote.list", json!({})).await, json!([]));
    find(&an, "Một").await;
}

/// A network cutting long connections: short polls still receive without any click.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "chờ hết một vòng hỏi 30 giây"]
async fn asking_now_and_then_still_brings_changes_in() {
    let server = TestServer::start().await;
    let (an, binh, _) = pair(&server).await;
    let binh = binh.bench;
    let mut settings = binh.call("settings.get", json!({})).await;
    settings["syncListen"] = json!("poll");
    binh.call("settings.set", json!({ "settings": settings }))
        .await;
    // The earlier listening task still holds a 25-second long poll; the next one follows the new
    // setting.
    tokio::time::sleep(Duration::from_secs(27)).await;
    let one = find(&an, "Một").await;
    set(&an, &one, json!({ "url": "https://a.test/hoi-dinh-ky" })).await;
    sync(&an).await;
    // While still waiting the old way the server reports at once and the change arrives
    // immediately.
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(item(&binh, &one).await["doc"]["url"], "https://a.test/1");
    let arrived = async {
        while item(&binh, &one).await["doc"]["url"] != "https://a.test/hoi-dinh-ky" {
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(70), arrived)
        .await
        .expect("vòng hỏi phải mang thay đổi về");
}

/// A full disk or unwritable file must be reported, not leave the status bar as if fine.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_file_that_cannot_be_written_is_said_out_loud_and_retried() {
    use std::os::unix::fs::PermissionsExt;

    let server = TestServer::start().await;
    let (an, binh, _) = pair(&server).await;
    let binh = binh.bench;
    let one = find(&an, "Một").await;
    let opened = binh.call("workspace.tree", json!({})).await;
    let shop = opened["collections"][0].as_str().unwrap().to_owned();
    let read = item(&binh, &shop).await;
    let folder = binh.dir().join("tai-ve/collections");
    let folder = fs::read_dir(folder)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    assert_eq!(read["doc"]["name"], "Cửa hàng 📚");
    let allow = |mode| fs::set_permissions(&folder, fs::Permissions::from_mode(mode)).unwrap();
    allow(0o500);

    let mut events = binh.app.events();
    set(&an, &one, json!({ "url": "https://a.test/khong-ghi-duoc" })).await;
    sync(&an).await;
    let stopped = heard(&mut events, |event| {
        let event = serde_json::to_value(event).unwrap();
        event["type"] == "syncChanged" && event["state"]["phase"] == "stopped"
    })
    .await;
    let state = serde_json::to_value(stopped).unwrap()["state"].clone();
    assert_eq!(state["why"], "failed", "{state}");
    assert!(
        !state["message"].as_str().unwrap_or_default().is_empty(),
        "{state}"
    );

    // Once fixed it is picked up without any click.
    allow(0o700);
    heard(&mut events, |event| {
        let event = serde_json::to_value(event).unwrap();
        event["type"] == "syncChanged" && event["state"]["phase"] == "idle"
    })
    .await;
    assert_eq!(
        item(&binh, &one).await["doc"]["url"],
        "https://a.test/khong-ghi-duoc"
    );
}

/// The network drops midway, even after the server wrote but before the answer returned: resending
/// must not write again.
#[tokio::test(flavor = "multi_thread")]
async fn a_connection_cut_at_any_point_never_sends_a_change_twice() {
    let server = TestServer::start().await;
    let proxy = CuttingProxy::start(server.address).await;
    let an = Bench::new().await;
    let peeked = an
        .call("remote.peek", json!({ "text": link(&server) }))
        .await;
    let id = an
        .call(
            "remote.signIn",
            json!({ "server": peeked["server"], "address": format!("https://{}", proxy.address), "pin": peeked["pin"],
                    "login": server.owner.login, "password": server.owner.password, "stay": true }),
        )
        .await["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let (shop, ..) = shop(&an).await;
    an.call("sync.connect", json!({ "server": id })).await;
    an.call("sync.setMode", json!({ "mode": "manual" })).await;

    let mut added = vec![];
    let cuts = [
        (Way::Down, 0),
        (Way::Down, 2000),
        (Way::Down, 2600),
        (Way::Down, 3200),
        (Way::Down, 4000),
        (Way::Up, 0),
        (Way::Up, 500),
        (Way::Up, 1500),
        (Way::Up, 2500),
        (Way::Up, 3500),
    ];
    for (round, (way, bytes)) in cuts.into_iter().enumerate() {
        let name = format!("Lượt {round}");
        added.push(an.add(Some(&shop), request(&name, "https://a.test")).await);
        proxy.cut_after(way, bytes);
        sync_fails(&an).await;
        proxy.heal();
        let state = sync(&an).await;
        assert_eq!(
            (&state["pending"], &state["phase"], &state["questions"]),
            (&json!(0), &json!("idle"), &json!(0)),
            "{state}"
        );
    }
    assert!(
        proxy.cuts() >= cuts.len() / 2,
        "chỉ cắt được {}",
        proxy.cuts()
    );

    let db = rusqlite::Connection::open(server.data().join("server.db")).unwrap();
    let versions = |id: &str| -> i64 {
        let query = "SELECT count(*) FROM item_version WHERE item = ?1";
        db.query_row(query, [id], |row| row.get(0)).unwrap()
    };
    for id in &added {
        assert_eq!(versions(id), 1, "{id} được ghi hơn một lần");
    }
    assert_eq!(versions(&shop), 1);
}

/// All text in the second machine's download directory.
fn downloaded(bench: &Bench) -> String {
    let mut text = String::new();
    let mut waiting = vec![bench.dir().join("tai-ve")];
    while let Some(dir) = waiting.pop() {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                waiting.push(path);
            } else {
                text += &fs::read_to_string(path).unwrap();
            }
        }
    }
    text
}

#[tokio::test(flavor = "multi_thread")]
async fn many_items_vanishing_stop_and_ask() {
    let server = TestServer::start().await;
    let (an, binh, _) = pair(&server).await;
    let binh = binh.bench;
    let shop = find(&an, "Cửa hàng 📚").await;
    for number in 0..10 {
        an.add(
            Some(&shop),
            request(&format!("R{number}"), "https://a.test"),
        )
        .await;
    }
    sync(&an).await;
    let folder = an.root().join("collections");
    let kept = an.dir().join("ban-chep");
    fs::rename(&folder, &kept).unwrap();
    let state = sync(&an).await;
    assert_eq!(
        (&state["phase"], &state["why"]),
        (&json!("stopped"), &json!("removals")),
        "{state}"
    );
    assert_eq!(state["removals"].as_array().unwrap().len(), 13);
    sync(&binh).await;
    find(&binh, "R3").await;

    let state = an
        .call("sync.allowRemoval", json!({ "allow": false }))
        .await;
    assert_eq!(state["phase"], "idle", "{state}");
    find(&an, "R3").await;
    find(&an, "Một").await;

    // The app deleting a whole folder itself need not ask.
    an.call(
        "item.remove",
        json!({ "ids": [find(&an, "Cửa hàng 📚").await] }),
    )
    .await;
    let state = sync(&an).await;
    assert_eq!(state["phase"], "idle", "{state}");
    sync(&binh).await;
    let tree = binh.call("workspace.tree", json!({})).await;
    assert_eq!(tree["collections"], json!([]), "{tree}");
}

#[tokio::test(flavor = "multi_thread")]
async fn emptying_the_trash_before_syncing_is_still_the_apps_own_deletion() {
    let server = TestServer::start().await;
    let (an, binh, _) = pair(&server).await;
    let binh = binh.bench;
    by_hand(&an).await;
    let shop = find(&an, "Cửa hàng 📚").await;
    for number in 0..10 {
        an.add(
            Some(&shop),
            request(&format!("R{number}"), "https://a.test"),
        )
        .await;
    }
    sync(&an).await;
    an.call("item.remove", json!({ "ids": [shop] })).await;
    let trash = an.call("trash.list", json!({})).await;
    let entries: Vec<&Value> = trash
        .as_array()
        .unwrap()
        .iter()
        .map(|one| &one["id"])
        .collect();
    an.call("trash.purge", json!({ "ids": entries })).await;
    let state = sync(&an).await;
    assert_eq!(state["phase"], "idle", "{state}");
    sync(&binh).await;
    let tree = binh.call("workspace.tree", json!({})).await;
    assert_eq!(tree["collections"], json!([]), "{tree}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_scratch_workspace_is_not_shared() {
    let server = TestServer::start().await;
    let mut bench = Bench::new().await;
    let id = sign_in(&bench, &server, &server.owner).await;
    let scratch = bench.call("workspace.scratch", json!({})).await;
    bench.workspace = scratch["id"].as_str().unwrap().into();
    let failed = bench.fails("sync.connect", json!({ "server": id })).await;
    assert!(
        failed.message.contains("scratch space"),
        "{}",
        failed.message
    );
    assert_eq!(bench.call("sync.state", json!({})).await["phase"], "off");
    let spaces = bench
        .call("remote.workspaces", json!({ "server": id }))
        .await;
    assert!(
        !spaces.to_string().contains("Scratch space"),
        "không được tạo gì trên server: {spaces}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_workspace_one_may_not_see_is_refused_in_words() {
    let server = TestServer::start().await;
    let (an, _second, id) = pair(&server).await;
    let shared = kho(&an, &id).await;
    let linh = server.person("Linh", None).await;
    let bench = Bench::new().await;
    let server_id = sign_in(&bench, &server, &linh).await;
    let path = bench.dir().join("khong-duoc");
    let failed = bench
        .fails(
            "sync.checkout",
            json!({ "server": server_id, "workspace": shared, "path": path }),
        )
        .await;
    assert!(
        failed.message.contains("no longer on the server"),
        "{}",
        failed.message
    );
    assert!(!path.exists());
}

/// A round changing state several times: the window only needs where it ends.
#[tokio::test(flavor = "multi_thread")]
async fn a_burst_of_state_changes_is_told_once() {
    let server = TestServer::start().await;
    let (an, _second, _) = pair(&server).await;
    by_hand(&an).await;
    tokio::time::sleep(Duration::from_millis(600)).await;
    let mut events = an.app.events();
    for _ in 0..10 {
        an.call("sync.pause", json!({})).await;
        an.call("sync.resume", json!({})).await;
    }
    an.call("sync.pause", json!({})).await;
    let mut told = vec![];
    let quiet = Duration::from_millis(600);
    while let Ok(Some(envelope)) = tokio::time::timeout(quiet, events.next()).await {
        let event = serde_json::to_value(envelope.event).unwrap();
        if event["type"] == "syncChanged" {
            told.push(event["state"]["phase"].clone());
        }
    }
    assert!(told.len() < 5, "{told:?}");
    assert_eq!(told.last(), Some(&json!("paused")), "{told:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn offline_work_is_sent_when_the_server_is_back() {
    let mut server = TestServer::start().await;
    let (an, binh, _) = pair(&server).await;
    let binh = binh.bench;
    let one = find(&an, "Một").await;
    server.stop().await;
    set(&an, &one, json!({ "url": "https://a.test/mat-mang" })).await;
    let state = sync(&an).await;
    assert_eq!(
        (&state["phase"], &state["pending"]),
        (&json!("offline"), &json!(1)),
        "{state}"
    );
    let mut events = an.app.events();
    server.restart().await;
    // Nobody clicks: the background task sends once reconnected.
    heard(&mut events, |event| {
        let event = serde_json::to_value(event).unwrap();
        event["type"] == "syncChanged"
            && event["state"]["pending"] == 0
            && event["state"]["phase"] == "idle"
    })
    .await;
    sync(&binh).await;
    assert_eq!(
        item(&binh, &one).await["doc"]["url"],
        "https://a.test/mat-mang"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn changes_go_out_and_come_in_without_a_click() {
    let server = TestServer::start().await;
    let (an, binh, _) = pair(&server).await;
    let binh = binh.bench;
    let one = find(&an, "Một").await;
    let mut events = binh.app.events();
    set(&an, &one, json!({ "url": "https://a.test/tu-gui" })).await;
    let arrived = async {
        loop {
            heard(&mut events, |event| {
                serde_json::to_value(event).unwrap()["type"] == "itemsChanged"
            })
            .await;
            if item(&binh, &one).await["doc"]["url"] == "https://a.test/tu-gui" {
                break;
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(20), arrived)
        .await
        .expect("máy kia phải nhận được");
}

#[tokio::test(flavor = "multi_thread")]
async fn signing_out_keeps_everything_and_nothing_secret_is_written() {
    let server = TestServer::start().await;
    let an = Bench::new().await;
    let mut events = an.app.events();
    let id = sign_in(&an, &server, &server.owner).await;
    let env = an
        .add(None, json!({ "kind": "environment", "name": "Thật", "variables": [{ "name": "token", "secret": true }] }))
        .await;
    let typed = fs::read_to_string(an.root().join("environments/that.yaml")).unwrap();
    let line = typed
        .lines()
        .find(|line| line.ends_with("secret: true"))
        .unwrap();
    let indent = " ".repeat(line.len() - line.trim_start_matches([' ', '-']).len());
    let typed = typed.replace(line, &format!("{line}\n{indent}value: go-tay-bi-mat-77"));
    fs::write(an.root().join("environments/that.yaml"), typed).unwrap();
    an.call("sync.connect", json!({ "server": id })).await;

    an.call("remote.signOut", json!({ "server": id })).await;
    let state = sync_fails(&an).await;
    assert_eq!(state["phase"], "signedOut", "{state}");
    assert!(item(&an, &env).await["doc"]["variables"][0]["name"] == "token");

    let token = server.owner.token.clone();
    let db = fs::read(an.data_dir().join("apivo.db")).unwrap();
    let diary = fs::read_to_string(an.data_dir().join("logs/apivo.log")).unwrap_or_default();
    let server_db = fs::read(server.data().join("server.db")).unwrap();
    for secret in [
        server.owner.password.as_str(),
        "go-tay-bi-mat-77",
        token.as_str(),
    ] {
        assert!(!contains(&db, secret), "apivo.db");
        assert!(!diary.contains(secret), "diary");
        assert!(!contains(&server_db, secret), "server.db");
    }
    // Events go to every window; errors show on screen.
    let error = an
        .fails("sync.connect", json!({ "server": id }))
        .await
        .message;
    let mut told = error;
    let quiet = Duration::from_millis(300);
    while let Ok(Some(event)) = tokio::time::timeout(quiet, events.next()).await {
        told.push_str(&serde_json::to_string(&event).unwrap());
    }
    assert!(told.contains("syncChanged"), "no event was heard");
    for secret in [
        server.owner.password.as_str(),
        "go-tay-bi-mat-77",
        token.as_str(),
    ] {
        assert!(!told.contains(secret), "event or error message");
    }
}

fn contains(bytes: &[u8], text: &str) -> bool {
    bytes
        .windows(text.len())
        .any(|part| part == text.as_bytes())
}

async fn sync_fails(bench: &Bench) -> Value {
    let _ = bench
        .app
        .call(Some(&bench.workspace), "sync.now", json!({}))
        .await;
    bench.call("sync.state", json!({})).await
}

#[tokio::test(flavor = "multi_thread")]
async fn joining_two_filled_workspaces_counts_first_and_asks_only_about_differences() {
    let server = TestServer::start().await;
    let (an, _second, id) = pair(&server).await;
    let shared = kho(&an, &id).await;
    let binh = Bench::new().await;
    let server_id = sign_in(&binh, &server, &server.owner).await;
    shop(&binh).await;
    let asked = json!({ "server": server_id, "workspace": shared });
    let found = binh.call("sync.preview", asked.clone()).await;
    assert_eq!(
        found,
        json!({ "here": 3, "there": 3, "same": 0, "differ": 0 })
    );
    let state = binh.call("sync.connect", asked).await;
    assert_eq!(state["phase"], "idle", "{state}");
    // Two trees with different IDs are both kept, with no conflict.
    assert_eq!(state["questions"], 0, "{state}");
    let tree = binh.call("workspace.tree", json!({})).await;
    assert_eq!(tree["collections"].as_array().unwrap().len(), 2, "{tree}");
    let again = binh
        .fails("sync.connect", json!({ "server": server_id }))
        .await;
    assert!(
        again.message.contains("already connected"),
        "{}",
        again.message
    );
}

/// Copies the directory, as a user carrying a workspace to another machine by hand.
fn copy_tree(from: &std::path::Path, to: &std::path::Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        match entry.file_type().unwrap().is_dir() {
            true => copy_tree(&entry.path(), &target),
            false => drop(fs::copy(entry.path(), target).unwrap()),
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn joining_a_copy_of_the_same_workspace_tells_how_much_differs_before_asking() {
    let server = TestServer::start().await;
    let (an, _second, id) = pair(&server).await;
    let shared = kho(&an, &id).await;
    let mut binh = Bench::new().await;
    let server_id = sign_in(&binh, &server, &server.owner).await;
    let path = binh.dir().join("chep-tay");
    copy_tree(&an.root(), &path);
    let opened = binh
        .app
        .call(None, "workspace.open", json!({ "path": path }))
        .await
        .unwrap();
    binh.workspace = opened["id"].as_str().unwrap().into();
    let copied = fs::read_dir(path.join("collections")).unwrap();
    let folder = copied.map(|entry| entry.unwrap().path()).next().unwrap();
    let file = fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|file| fs::read_to_string(file).unwrap().contains("a.test/1"))
        .unwrap();
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, text.replace("a.test/1", "b.test/1")).unwrap();
    binh.call("workspace.reload", json!({})).await;

    let asked = json!({ "server": server_id, "workspace": shared });
    let found = binh.call("sync.preview", asked.clone()).await;
    assert_eq!(
        found,
        json!({ "here": 3, "there": 3, "same": 2, "differ": 1 })
    );
    let state = binh.call("sync.connect", asked).await;
    assert_eq!(state["questions"], 1, "{state}");
}

#[tokio::test(flavor = "multi_thread")]
async fn losing_sight_puts_things_in_the_trash_and_they_come_back_as_new_items() {
    let server = TestServer::start().await;
    let an = Bench::new().await;
    let id = sign_in(&an, &server, &server.owner).await;
    let (kept, _, _) = shop(&an).await;
    let other = an
        .add(None, json!({ "kind": "collection", "name": "Riêng" }))
        .await;
    an.add(Some(&other), request("Kín", "https://a.test/kin"))
        .await;
    an.call(
        "sync.connect",
        json!({ "server": id, "workspace": WORKSPACE }),
    )
    .await;

    let linh = server.person("linh", Some("editor")).await;
    let bench = Bench::new().await;
    let server_id = sign_in(&bench, &server, &linh).await;
    bench
        .call(
            "sync.connect",
            json!({ "server": server_id, "workspace": WORKSPACE }),
        )
        .await;
    let secret = find(&bench, "Riêng").await;
    let account = linh.account.clone();
    server
        .write(move |tx| {
            tx.db
                .execute("DELETE FROM role_grant WHERE holder = ?1", [&account])?;
            tx.db.execute(
                "INSERT INTO role_grant (holder, scope, place, root, role, owner, at)
                 VALUES (?1, 'root', ?2, ?3, 'editor', ?1, ?4)",
                rusqlite::params![account, WORKSPACE, kept, tx.now],
            )?;
            Ok(())
        })
        .await;
    sync(&bench).await;
    let tree = bench.call("workspace.tree", json!({})).await;
    assert_eq!(tree["nodes"][&secret], Value::Null, "{tree}");
    let trash = bench.call("trash.list", json!({})).await;
    let entry = trash
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["name"] == "Riêng")
        .unwrap();
    assert_eq!(entry["reason"], json!({ "why": "unseen" }));
    let restored = bench
        .call("trash.restore", json!({ "id": entry["id"] }))
        .await;
    assert_ne!(restored["id"], secret.as_str());
    find(&bench, "Kín").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_was_shared_after_the_backup_is_sent_again_after_a_restore() {
    restored_and_sent_again(true).await;
}

/// The server then has new keys, and every machine connects with the new invite link.
#[tokio::test(flavor = "multi_thread")]
async fn it_is_sent_again_even_when_the_recovery_code_was_lost() {
    restored_and_sent_again(false).await;
}

async fn restored_and_sent_again(with_code: bool) {
    let mut server = TestServer::start().await;
    let (an, binh, id) = pair(&server).await;
    let binh = binh.bench;
    by_hand(&an).await;
    by_hand(&binh).await;
    let away = tempfile::tempdir().unwrap();
    let file = away.path().join("team.apivobackup");
    server.back_up(&file).unwrap();

    let shop = find(&an, "Cửa hàng 📚").await;
    an.add(Some(&shop), request("Ba", "https://a.test/3")).await;
    let one = find(&an, "Một").await;
    set(&an, &one, json!({ "url": "https://a.test/sau-ban-sao" })).await;
    sync(&an).await;
    sync(&binh).await;

    let code = with_code.then(|| server.recovery.clone());
    server
        .lose_and_restore(&file, code.as_deref(), false)
        .await
        .unwrap();
    // The owner's saved connection still carries the old certificate.
    server.owner = server.reconnect(&server.owner);
    // Every session ended with the restore, so each machine signs in again.
    for bench in [&an, &binh] {
        sign_in(bench, &server, &server.owner).await;
        let state = sync(bench).await;
        assert_eq!(
            (&state["pending"], &state["phase"]),
            (&json!(0), &json!("idle")),
            "{state}"
        );
    }

    // A machine that joins now gets what the backup did not have.
    let mut third = Bench::new().await;
    let server_id = sign_in(&third, &server, &server.owner).await;
    let path = third.dir().join("tai-lai");
    let shared = kho(&an, &id).await;
    let params = json!({ "server": server_id, "workspace": shared, "path": path });
    third.call("sync.checkout", params).await;
    let opened = third
        .app
        .call(None, "workspace.open", json!({ "path": path }))
        .await
        .unwrap();
    third.workspace = opened["id"].as_str().unwrap().into();
    by_hand(&third).await;
    let added = find(&third, "Ba").await;
    assert_eq!(item(&third, &added).await["doc"]["url"], "https://a.test/3");
    let changed = find(&third, "Một").await;
    assert_eq!(
        item(&third, &changed).await["doc"]["url"],
        "https://a.test/sau-ban-sao"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn two_machines_taking_the_same_specification_end_up_alike() {
    let api = apivo_testkit::Server::start();
    api.reply("/api.yaml", apivo_testkit::Reply::text(crate::spec::OLD));
    let server = TestServer::start().await;
    let (an, binh, _) = pair(&server).await;
    let binh = binh.bench;
    let source = json!({ "type": "text", "text": api.url("/api.yaml") });
    let shop = crate::spec::import(&an, source).await;
    for bench in [&an, &binh] {
        by_hand(bench).await;
    }
    sync(&binh).await;

    // A new operation in a folder the collection does not have yet.
    let owners = "  /keepers:
    get: { summary: List keepers, tags: [keepers], responses: { '200': { description: ok } } }
";
    api.reply(
        "/api.yaml",
        apivo_testkit::Reply::text(format!("{}{owners}", crate::spec::newer())),
    );
    for bench in [&an, &binh] {
        let params = json!({ "collection": shop, "allow": true });
        let found = bench.call("spec.compare", params).await;
        let changes: Vec<Value> = found["changes"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|one| one["kind"] == "update" || one["kind"] == "new")
            .map(|one| one["n"].clone())
            .collect();
        let params = json!({ "comparison": found["id"], "changes": changes });
        bench.call("spec.apply", params).await;
    }
    sync(&an).await;
    sync(&binh).await;
    let state = sync(&an).await;
    let other = sync(&binh).await;
    assert_eq!(
        (&state["questions"], &other["questions"]),
        (&json!(0), &json!(0)),
        "{state:#} {other:#}"
    );

    let shape = async |bench: &Bench| {
        let tree = bench.call("workspace.tree", json!({})).await;
        let mut names: Vec<String> = tree["nodes"]
            .as_object()
            .unwrap()
            .values()
            .map(|node| format!("{} {}", node["kind"], node["name"]))
            .collect();
        names.sort();
        names
    };
    assert_eq!(shape(&an).await, shape(&binh).await);
    let folders = shape(&an).await;
    let keepers = folders.iter().filter(|one| one.contains("keepers")).count();
    assert_eq!(keepers, 2, "one folder and one request: {folders:#?}");
    for bench in [&an, &binh] {
        let params = json!({ "collection": shop, "allow": true });
        let again = bench.call("spec.compare", params).await;
        let left: Vec<&Value> = again["changes"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|one| one["kind"] != "gone")
            .collect();
        assert!(left.is_empty(), "{again:#}");
    }
}
