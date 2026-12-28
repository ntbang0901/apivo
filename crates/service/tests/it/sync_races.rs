//! Những việc chen vào giữa một lượt đồng bộ, và chữ vừa đổi trong lúc người dùng còn đang chọn.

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
    // Cắm lại ổ đĩa hay đổi lại nhánh Git: mọi thứ về đủ, không còn gì để hỏi.
    let mut events = an.app.events();
    fs::rename(&kept, &folder).unwrap();
    let settled = heard(&mut events, |event| {
        let event = serde_json::to_value(event).unwrap();
        event["type"] == "syncChanged" && event["state"]["phase"] == "idle"
    });
    tokio::time::timeout(Duration::from_secs(20), settled)
        .await
        .expect("phải tự đồng bộ tiếp");
    assert_eq!(
        an.call("sync.state", json!({})).await["removals"],
        json!([])
    );
}

/// Máy đi qua một đường mà bài thử giữ câu trả lời lại được.
async fn behind(proxy: &CuttingProxy, server: &TestServer) -> (Bench, String) {
    let bench = Bench::new().await;
    let peeked = bench
        .call("remote.peek", json!({ "text": link(server) }))
        .await;
    let signed = bench
        .call(
            "remote.signIn",
            json!({ "address": format!("https://{}", proxy.address), "pin": peeked["pin"],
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
    let (an, _, id) = pair(&server).await;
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

    // Nối lại vẫn chạy bình thường, không dính gì của lượt cũ.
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
