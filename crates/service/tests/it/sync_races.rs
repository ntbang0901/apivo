//! Things slipping into a sync round, and text changing while the user is still choosing.

use std::{fs, time::Duration};

use s1post_server::testing::TestServer;
use serde_json::{Value, json};

use crate::{
    support::{Bench, cutting_proxy::CuttingProxy, heard, request},
    sync::{asked, by_hand, clash, find, item, link, pair, set, shop, sync},
};

async fn url(bench: &Bench, id: &str) -> Value {
    item(bench, id).await["doc"]["url"].clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn undoing_a_choice_keeps_what_was_typed_after_it() {
    let server = TestServer::start().await;
    let (an, binh, _) = pair(&server).await;
    let binh = binh.bench;
    for bench in [&an, &binh] {
        by_hand(bench).await;
    }
    let one = clash(&an, &binh, 1).await;
    let question = asked(&an).await;
    let answered = an
        .call(
            "sync.answer",
            json!({ "question": question["id"], "take": "theirs" }),
        )
        .await;
    set(&an, &one, json!({ "description": "gõ sau khi chọn" })).await;
    an.call("sync.undoAnswer", json!({ "undo": answered["undo"] }))
        .await;
    assert_eq!(url(&an, &one).await, "https://binh.test/1");
    assert_eq!(
        item(&an, &one).await["doc"]["description"],
        "gõ sau khi chọn"
    );
    assert_eq!(asked(&an).await["id"], question["id"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn undoing_a_choice_never_overwrites_the_same_part_typed_again() {
    let server = TestServer::start().await;
    let (an, binh, _) = pair(&server).await;
    let binh = binh.bench;
    for bench in [&an, &binh] {
        by_hand(bench).await;
    }
    let one = clash(&an, &binh, 1).await;
    let question = asked(&an).await;
    let answered = an
        .call(
            "sync.answer",
            json!({ "question": question["id"], "take": "theirs" }),
        )
        .await;
    set(&an, &one, json!({ "url": "https://an.test/go-lai" })).await;
    let undo = json!({ "undo": answered["undo"] });
    let failed = an.fails("sync.undoAnswer", undo).await;
    assert!(failed.message.contains("changed"), "{}", failed.message);
    assert_eq!(url(&an, &one).await, "https://an.test/go-lai");
}

#[tokio::test(flavor = "multi_thread")]
async fn merging_by_hand_keeps_what_arrived_meanwhile() {
    let server = TestServer::start().await;
    let (an, binh, _) = pair(&server).await;
    let binh = binh.bench;
    for bench in [&an, &binh] {
        by_hand(bench).await;
    }
    let one = clash(&an, &binh, 1).await;
    let question = asked(&an).await;
    let from = question["current"].as_str().unwrap().to_owned();
    // While An is still merging, Bình adds a description and it arrives on An's machine.
    set(&binh, &one, json!({ "description": "của Bình" })).await;
    sync(&binh).await;
    sync(&an).await;
    let text = from.replace("binh.test/1", "ghep.test/1");
    an.call(
        "sync.answer",
        json!({ "question": question["id"], "take": "merged", "text": text, "from": from }),
    )
    .await;
    assert_eq!(url(&an, &one).await, "https://ghep.test/1");
    assert_eq!(item(&an, &one).await["doc"]["description"], "của Bình");

    // If the very spot being merged also changed, do not overwrite, and say so.
    let one = clash(&an, &binh, 2).await;
    let question = asked(&an).await;
    let from = question["current"].as_str().unwrap().to_owned();
    set(&an, &one, json!({ "url": "https://an.test/moi-hon" })).await;
    let text = from.replace("binh.test/2", "ghep.test/2");
    let failed = an
        .fails(
            "sync.answer",
            json!({ "question": question["id"], "take": "merged", "text": text, "from": from }),
        )
        .await;
    assert!(failed.message.contains("changed"), "{}", failed.message);
    assert_eq!(url(&an, &one).await, "https://an.test/moi-hon");
}

#[tokio::test(flavor = "multi_thread")]
async fn things_that_came_back_on_their_own_are_not_asked_about() {
    let server = TestServer::start().await;
    let (an, _binh, _) = pair(&server).await;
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
    assert_eq!(state["why"], "removals", "{state}");
    // Drive plugged back or Git branch switched back: everything returns and nothing is left to
    // ask.
    let mut events = an.app.events();
    fs::rename(&kept, &folder).unwrap();
    let settled = heard(&mut events, |event| {
        let event = serde_json::to_value(event).unwrap();
        event["type"] == "syncChanged" && event["state"]["phase"] == "idle"
    });
    tokio::time::timeout(Duration::from_secs(20), settled)
        .await
        .expect("it must keep syncing on its own");
    assert_eq!(
        an.call("sync.state", json!({})).await["removals"],
        json!([])
    );
}

/// A machine going through a route where the test can hold back answers.
async fn behind(proxy: &CuttingProxy, server: &TestServer) -> (Bench, String) {
    let bench = Bench::new().await;
    let peeked = bench
        .call("remote.peek", json!({ "text": link(server) }))
        .await;
    let signed = bench
        .call(
            "remote.signIn",
            json!({ "server": peeked["server"], "address": format!("https://{}", proxy.address), "pin": peeked["pin"],
                    "login": server.owner.login, "password": server.owner.password, "stay": true }),
        )
        .await;
    let id = signed["id"].as_str().unwrap().to_owned();
    (bench, id)
}

#[tokio::test(flavor = "multi_thread")]
async fn an_answer_that_arrives_after_disconnecting_changes_nothing() {
    let server = TestServer::start().await;
    let proxy = CuttingProxy::start(server.address).await;
    let (an, _second, id) = pair(&server).await;
    let spaces = an.call("remote.workspaces", json!({ "server": id })).await;
    let shared = spaces.as_array().unwrap().iter();
    let shared = shared.clone().find(|one| one["name"] == "Kho").unwrap()["id"].clone();
    let (binh, id) = behind(&proxy, &server).await;
    let to = json!({ "server": id, "workspace": shared });
    binh.call("sync.connect", to.clone()).await;
    by_hand(&binh).await;

    let shop = find(&an, "Cửa hàng 📚").await;
    an.add(Some(&shop), request("Về muộn", "https://a.test"))
        .await;
    sync(&an).await;
    proxy.hold_answers(true);
    let (app, workspace) = (binh.app.clone(), binh.workspace.clone());
    let round = tokio::spawn(async move {
        let _ = app.call(Some(&workspace), "sync.now", json!({})).await;
    });
    tokio::time::sleep(Duration::from_millis(500)).await;
    binh.call("sync.disconnect", json!({})).await;
    proxy.hold_answers(false);
    round.await.unwrap();
    let tree = binh.call("workspace.tree", json!({})).await;
    assert!(!tree.to_string().contains("Về muộn"), "{tree}");
    assert_eq!(binh.call("sync.state", json!({})).await["phase"], "off");

    // Reconnecting works as usual, untouched by the old round.
    let state = binh.call("sync.connect", to).await;
    assert_eq!(state["phase"], "idle", "{state}");
    find(&binh, "Về muộn").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn connecting_twice_at_once_makes_one_workspace() {
    let server = TestServer::start().await;
    let an = Bench::new().await;
    let id = crate::sync::sign_in(&an, &server, &server.owner).await;
    shop(&an).await;
    let join = || {
        an.app
            .call(Some(&an.workspace), "sync.connect", json!({ "server": id }))
    };
    let (first, second) = tokio::join!(join(), join());
    assert!(first.is_ok() != second.is_ok(), "{first:?} {second:?}");
    let spaces = an.call("remote.workspaces", json!({ "server": id })).await;
    let ours = spaces.as_array().unwrap().iter();
    assert_eq!(
        ours.filter(|one| one["name"] == "Kho").count(),
        1,
        "{spaces}"
    );
    let state = sync(&an).await;
    assert_eq!(state["phase"], "idle", "{state}");
}

#[tokio::test(flavor = "multi_thread")]
async fn odd_names_and_text_look_the_same_on_both_machines() {
    let server = TestServer::start().await;
    let (an, binh, _) = pair(&server).await;
    let binh = binh.bench;
    let shop = find(&an, "Cửa hàng 📚").await;
    let long = "dài ".repeat(5000);
    for name in [
        "",
        " ",
        "Trùng",
        "Trùng",
        "trùng",
        "🎉🎉",
        "../../etc/passwd",
        "CON",
        "a\nb: c",
        "# không phải chú thích",
        "null",
        "1e3",
        long.as_str(),
    ] {
        let mut doc = request(name, "https://a.test/{{biến}}?q=đ&x= ");
        doc["body"] =
            json!({ "type": "text", "text": "dòng 1\r\ndòng 2\n\n\ttab 🎉\u{0}\u{feff}" });
        doc["description"] = json!("---\n- {{x}}: |\n  ...\n");
        an.add(Some(&shop), doc).await;
    }
    let state = sync(&an).await;
    assert_eq!(state["pending"], 0, "{state}");
    assert_eq!(state["held"], 0, "{state}");
    let state = sync(&binh).await;
    assert_eq!(
        (&state["pending"], &state["questions"], &state["held"]),
        (&json!(0), &json!(0), &json!(0)),
        "{state}"
    );
    let children = |tree: Value, shop: &str| tree["nodes"][shop]["children"].clone();
    let here = children(an.call("workspace.tree", json!({})).await, &shop);
    let there = children(binh.call("workspace.tree", json!({})).await, &shop);
    assert_eq!(here, there);
    assert_eq!(here.as_array().unwrap().len(), 15);
    for id in here.as_array().unwrap() {
        let id = id.as_str().unwrap();
        let (mine, theirs) = (item(&an, id).await, item(&binh, id).await);
        assert_eq!(mine["doc"], theirs["doc"]);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn looking_before_joining_writes_nothing() {
    let server = TestServer::start().await;
    let an = Bench::new().await;
    let id = crate::sync::sign_in(&an, &server, &server.owner).await;
    let path = an.root().join("environments/go-tay.yaml");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let typed = "# viết tay\nkind: environment\nname: Gõ tay\n";
    fs::write(&path, typed).unwrap();
    an.call("workspace.reload", json!({})).await;
    let found = an.call("sync.preview", json!({ "server": id })).await;
    assert_eq!(found["here"], 1, "{found}");
    assert_eq!(fs::read_to_string(&path).unwrap(), typed);
}

/// Anyone who asks learns the server ID, so another place claiming it must be pointed out before
/// signing in.
#[tokio::test(flavor = "multi_thread")]
async fn a_place_claiming_to_be_a_known_server_is_pointed_out() {
    let server = TestServer::start().await;
    let (an, _binh, id) = pair(&server).await;
    let same = an
        .call("remote.peek", json!({ "text": link(&server) }))
        .await;
    assert_eq!(same["moved"], Value::Null, "{same}");

    let db = rusqlite::Connection::open(an.data_dir().join("s1post.db")).unwrap();
    db.execute(
        "UPDATE remote SET address = 'https://that.test/', pin = x'07' WHERE id = ?1",
        [&id],
    )
    .unwrap();
    let other = an
        .call("remote.peek", json!({ "text": link(&server) }))
        .await;
    assert_eq!(
        other["moved"],
        json!({ "from": "https://that.test/", "workspaces": ["Kho"] }),
        "{other}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_that_cannot_be_read_is_not_called_synced() {
    let server = TestServer::start().await;
    let (an, _binh, _) = pair(&server).await;
    by_hand(&an).await;
    let place = an
        .add(None, json!({ "kind": "environment", "name": "Nhà" }))
        .await;
    sync(&an).await;
    let path = an.root().join("environments/nha.yaml");
    let good = fs::read_to_string(&path).unwrap();
    fs::write(&path, "{{{ hỏng").unwrap();
    // The file changes from outside; the app notices a moment later.
    let mut state = json!(null);
    for _ in 0..50 {
        state = sync(&an).await;
        if state["held"] == 1 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(state["held"], 1, "{state}");
    let held = an.call("sync.held", json!({})).await;
    assert_eq!(
        held,
        json!([{ "id": place, "name": "Nhà", "reason": "broken" }])
    );

    fs::write(&path, good).unwrap();
    for _ in 0..50 {
        state = sync(&an).await;
        if state["held"] == 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(state["held"], 0, "{state}");
}
