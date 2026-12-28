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
