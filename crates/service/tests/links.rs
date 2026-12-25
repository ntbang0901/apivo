mod support;

use serde_json::{Value, json};
use support::{Bench, request};

async fn shop(bench: &Bench) -> String {
    let doc = json!({ "kind": "collection", "name": "Cửa hàng" });
    bench.add(None, doc).await
}

async fn save(bench: &Bench, id: &str, change: impl FnOnce(&mut Value)) {
    let view = bench.call("item.read", json!({ "id": id })).await;
    let mut doc = view["doc"].clone();
    change(&mut doc);
    let params = json!({ "id": id, "doc": doc, "revision": view["revision"] });
    bench.call("item.save", params).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_linked_copy_sends_what_its_origin_says_now() {
    let server = s1post_testkit::Server::start();
    let bench = Bench::new().await;
    let shop = shop(&bench).await;
    let origin = bench
        .add(Some(&shop), request("Gốc", server.url("/anything/cu")))
        .await;
    let params = json!({ "ids": [origin], "place": { "parent": shop } });
    let linked = bench.call("item.link", params).await;
    let copy = linked["ids"][0].as_str().unwrap();
    assert_eq!(
        bench.node(copy).await["link"],
        json!({ "to": origin, "lost": false })
    );

    let url = server.url("/anything/moi");
    save(&bench, &origin, |doc| doc["url"] = json!(url)).await;
    let view = bench.call("item.read", json!({ "id": copy })).await;
    assert_eq!(view["doc"]["url"], json!(url));
    let sent = bench
        .send(json!({ "item": copy, "doc": view["doc"] }))
        .await;
    assert_eq!(sent["response"]["status"], 200, "{sent}");

    let removed = bench.call("item.remove", json!({ "ids": [origin] })).await;
    assert_eq!(removed["detached"], 1);
    let view = bench.call("item.read", json!({ "id": copy })).await;
    assert_eq!(view["doc"]["url"], json!(url));
    assert_eq!(bench.node(copy).await["link"], Value::Null);

    let params = json!({ "id": removed["trash"][0] });
    bench.call("trash.restore", params).await;
    assert_eq!(bench.node(copy).await["link"]["to"], json!(origin));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_linked_copy_can_follow_another_request() {
    let bench = Bench::new().await;
    let shop = shop(&bench).await;
    let one = bench
        .add(Some(&shop), request("Một", "http://a.test"))
        .await;
    let two = bench
        .add(Some(&shop), request("Hai", "http://b.test"))
        .await;
    let params = json!({ "ids": [one], "place": { "parent": shop, "index": 0 } });
    let linked = bench.call("item.link", params).await;
    let copy = linked["ids"][0].as_str().unwrap();
    bench
        .call("item.relink", json!({ "id": copy, "to": two }))
        .await;
    assert_eq!(bench.node(copy).await["url"], "http://b.test");
    let error = bench
        .fails("item.relink", json!({ "id": two, "to": copy }))
        .await;
    assert!(error.message.contains("vòng"), "{}", error.message);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_move_can_be_undone() {
    let bench = Bench::new().await;
    let shop = shop(&bench).await;
    let mut ids = vec![];
    for name in ["Một", "Hai", "Ba"] {
        let doc = request(name, "http://a.test");
        ids.push(bench.add(Some(&shop), doc).await);
    }
    let store = bench
        .add(None, json!({ "kind": "collection", "name": "Kho" }))
        .await;
    let params = json!({ "ids": [ids[2], ids[0]], "place": { "parent": store } });
    let moved = bench.call("item.move", params).await;
    assert_eq!(
        bench.node(&store).await["children"],
        json!([ids[2], ids[0]])
    );
    bench
        .call("item.putBack", json!({ "places": moved["undo"] }))
        .await;
    assert_eq!(bench.node(&shop).await["children"], json!(ids));
    assert_eq!(bench.node(&store).await["children"], json!([]));
}
