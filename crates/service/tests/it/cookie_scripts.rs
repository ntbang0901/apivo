//! A script reads cookies of a host other than the request's only when the user agrees.

use s1post_service::{AppEvent, Events};
use s1post_testkit::Server;
use serde_json::{Value, json};

use crate::support::{Bench, heard, request};

const READ: &str = "const jar = pm.cookies.jar();
    await jar.set('http://ngan-hang.test/', 'phien=1234567');
    const phien = await jar.get('http://ngan-hang.test/', 'phien');
    pm.test('đọc được', () => pm.expect(phien).to.equal('1234567'));";

struct Shop {
    bench: Bench,
    _server: Server,
    collection: String,
    item: String,
}

async fn shop() -> Shop {
    let bench = Bench::new().await;
    let server = Server::start();
    let collection = json!({ "kind": "collection", "name": "Cửa hàng" });
    let collection = bench.add(None, collection).await;
    let mut doc = request("Xem đơn", server.url("/"));
    doc["scripts"] = json!({ "afterResponse": READ });
    let item = bench.add(Some(&collection), doc).await;
    Shop {
        bench,
        _server: server,
        collection,
        item,
    }
}

impl Shop {
    async fn doc(&self) -> Value {
        let params = json!({ "id": self.item });
        self.bench.call("item.read", params).await["doc"].clone()
    }

    async fn send(&self, doc: &Value) -> Value {
        let mut doc = doc.clone();
        doc.as_object_mut().unwrap().remove("kind");
        self.bench
            .send(json!({ "doc": doc, "item": self.item }))
            .await
    }

    /// Sends and answers the first question. Returns that question.
    async fn send_and(&self, doc: &Value, reply: &str) -> (Value, Value) {
        let mut events = self.bench.app.events();
        let answering = answer(&self.bench, &mut events, reply);
        tokio::join!(self.send(doc), answering)
    }

    async fn grants(&self) -> Value {
        self.bench.call("cookies.grants", json!({})).await
    }
}

async fn answer(bench: &Bench, events: &mut Events, reply: &str) -> Value {
    let asked = |event: &AppEvent| matches!(event, AppEvent::Asked { .. });
    let AppEvent::Asked { ask } = heard(events, asked).await else {
        unreachable!()
    };
    let params = json!({ "id": ask.id, "answer": reply });
    bench.call("asks.answer", params).await;
    serde_json::to_value(ask.about).unwrap()
}

fn passed(report: &Value) -> bool {
    report["tests"][0]["state"] == "passed"
}

#[tokio::test(flavor = "multi_thread")]
async fn reading_the_cookies_of_another_site_asks_first() {
    let shop = shop().await;
    let doc = shop.doc().await;
    let (report, about) = shop.send_and(&doc, "deny").await;
    assert_eq!(
        about,
        json!({
            "type": "cookies", "owner": "Cửa hàng", "single": false, "place": "Xem đơn",
            "source": READ, "phase": "afterResponse", "request": "Xem đơn",
            "host": "ngan-hang.test", "changed": false,
        })
    );
    let error = report["scriptErrors"][0]["message"].as_str().unwrap();
    assert!(
        error.contains("is not allowed to read cookies of ngan-hang.test"),
        "{error}"
    );

    let (report, _) = shop.send_and(&doc, "once").await;
    assert!(passed(&report), "{report}");
    assert_eq!(shop.grants().await, json!([]));
    // The next send asks again. With no answer it is denied.
    assert!(!passed(&shop.send(&doc).await));
}

#[tokio::test(flavor = "multi_thread")]
async fn always_is_listed_and_can_be_taken_back_and_a_script_changed_outside_asks_again() {
    let shop = shop().await;
    let doc = shop.doc().await;
    let (report, _) = shop.send_and(&doc, "always").await;
    assert!(passed(&report), "{report}");
    assert!(passed(&shop.send(&doc).await));
    let grants = shop.grants().await;
    assert_eq!(grants[0]["owner"], json!(shop.collection));
    assert_eq!(grants[0]["name"], "Cửa hàng");
    assert_eq!(grants[0]["host"], "ngan-hang.test");

    // Editing inside the app does not ask again.
    let mut edited = doc.clone();
    edited["scripts"]["afterResponse"] = json!(format!("{READ} // sửa"));
    assert!(passed(&shop.send(&edited).await));
    let saved = json!({ "id": shop.item, "doc": edited });
    shop.bench.call("item.save", saved).await;

    // Editing outside, such as pulling from Git, asks again.
    let read = json!({ "id": shop.item });
    let path = shop.bench.call("item.read", read).await;
    let path = path["path"].as_str().unwrap();
    let text = std::fs::read_to_string(path).unwrap();
    std::fs::write(path, text.replace("// sửa", "// người khác sửa")).unwrap();
    shop.bench.call("workspace.reload", json!({})).await;
    let outside = shop.doc().await;
    let (report, about) = shop.send_and(&outside, "deny").await;
    assert!(!passed(&report));
    assert_eq!(about["changed"], true);

    let grant = json!({ "owner": grants[0]["owner"], "host": "ngan-hang.test" });
    shop.bench.call("cookies.revoke", grant).await;
    assert_eq!(shop.grants().await, json!([]));
    let (_, about) = shop.send_and(&doc, "deny").await;
    assert_eq!(about["changed"], false);
}
