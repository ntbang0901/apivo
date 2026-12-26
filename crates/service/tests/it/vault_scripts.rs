//! Script chỉ dùng được két khi người dùng đã đồng ý, và chỉ đúng script người dùng đã đồng ý.

use s1post_service::{AppEvent, AppSettings, Events};
use s1post_testkit::Server;
use serde_json::{Value, json};

use crate::support::{Bench, heard, request};

const VALUE: &str = "gia-tri-9f3a71c2";
const READ: &str = "const khoa = await pm.vault.get('khóa');
    pm.test('đọc được', () => pm.expect(khoa).to.have.lengthOf(16));
    console.log('thấy', khoa);";

struct Shop {
    bench: Bench,
    server: Server,
    collection: String,
    item: String,
}

async fn shop(script: &str) -> Shop {
    let bench = Bench::new().await;
    let server = Server::start();
    let params = json!({ "name": "khóa", "value": VALUE });
    bench.call("vault.add", params).await;
    let collection = json!({ "kind": "collection", "name": "Cửa hàng" });
    let collection = bench.add(None, collection).await;
    let mut doc = request("Xem đơn", server.url("/"));
    doc["scripts"] = json!({ "afterResponse": script });
    let item = bench.add(Some(&collection), doc).await;
    Shop {
        bench,
        server,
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

    /// Gửi rồi trả lời câu hỏi đầu tiên. Trả về câu hỏi đó.
    async fn send_and(&self, doc: &Value, reply: &str) -> (Value, Value) {
        let mut events = self.bench.app.events();
        let (report, about) = tokio::join!(self.send(doc), answer(&self.bench, &mut events, reply));
        (report, about)
    }
}

async fn answer(bench: &Bench, events: &mut Events, reply: &str) -> Value {
    let asked = |event: &AppEvent| matches!(event, AppEvent::VaultAsked { .. });
    let AppEvent::VaultAsked { ask } = heard(events, asked).await else {
        unreachable!()
    };
    let params = json!({ "id": ask.id, "answer": reply });
    bench.call("vault.answer", params).await;
    serde_json::to_value(ask.about).unwrap()
}

fn passed(report: &Value) -> bool {
    report["tests"][0]["state"] == "passed"
}

#[tokio::test(flavor = "multi_thread")]
async fn the_question_says_who_asks_for_what() {
    let shop = shop(READ).await;
    let doc = shop.doc().await;
    let (report, about) = shop.send_and(&doc, "deny").await;
    assert_eq!(
        about,
        json!({
            "type": "script", "owner": "Cửa hàng", "single": false, "place": "Xem đơn",
            "source": READ, "phase": "afterResponse", "request": "Xem đơn", "action": "read",
            "names": ["khóa"], "changed": false,
        })
    );
    let error = report["scriptErrors"][0]["message"].as_str().unwrap();
    assert!(error.contains("không được phép dùng \"khóa\""), "{error}");

    let (report, _) = shop.send_and(&doc, "once").await;
    assert!(passed(&report), "{report}");
    let console = shop.bench.call("console.list", json!({})).await;
    let console = console.to_string();
    assert!(console.contains("****") && !console.contains(VALUE));
    // "Lần này" hết hiệu lực khi gửi xong. Không ai trả lời thì là không được.
    assert!(!passed(&shop.send(&doc).await));
}

#[tokio::test(flavor = "multi_thread")]
async fn always_covers_the_scripts_of_that_moment_and_can_be_taken_back() {
    let shop = shop(READ).await;
    let doc = shop.doc().await;
    let (report, _) = shop.send_and(&doc, "always").await;
    assert!(passed(&report));
    assert!(passed(&shop.send(&doc).await));
    let grants = shop.bench.call("vault.grants", json!({})).await;
    assert_eq!(grants[0]["name"], "Cửa hàng");
    assert_eq!(grants[0]["workspaceName"], "Kho");
    assert_eq!(grants[0]["owner"], json!(shop.collection));

    // Sửa ngay trong app thì không phải hỏi lại, kể cả khi chưa lưu.
    let mut edited = doc.clone();
    edited["scripts"]["afterResponse"] = json!(format!("{READ} // sửa"));
    assert!(passed(&shop.send(&edited).await));
    let saved = json!({ "id": shop.item, "doc": edited });
    shop.bench.call("item.save", saved).await;
    assert!(passed(&shop.send(&edited).await));

    // Sửa từ bên ngoài thì hỏi lại, và nói rõ là script đã đổi.
    let path = shop
        .bench
        .call("item.read", json!({ "id": shop.item }))
        .await;
    let path = path["path"].as_str().unwrap();
    let text = std::fs::read_to_string(path).unwrap();
    std::fs::write(path, text.replace("// sửa", "// người khác sửa")).unwrap();
    shop.bench.call("workspace.reload", json!({})).await;
    let outside = shop.doc().await;
    let script = outside["scripts"]["afterResponse"].as_str().unwrap();
    assert!(script.contains("người khác sửa"));
    let (report, about) = shop.send_and(&outside, "deny").await;
    assert!(!passed(&report));
    assert_eq!(about["changed"], true);
    // Rồi sửa tiếp trong app cũng không làm bản lạ đó thành được phép.
    let mut again = outside.clone();
    again["scripts"]["afterResponse"] = json!(format!("{script} // thêm"));
    assert!(!passed(&shop.send(&again).await));

    let grant = json!({ "workspace": grants[0]["workspace"], "owner": grants[0]["owner"] });
    shop.bench.call("vault.revoke", grant).await;
    assert!(!passed(&shop.send(&doc).await));
}

#[tokio::test(flavor = "multi_thread")]
async fn scripts_can_be_kept_out_entirely() {
    let shop = shop(READ).await;
    let settings = shop.bench.call("settings.get", json!({})).await;
    let mut settings: Value = settings;
    settings["vault"]["scripts"] = json!("never");
    let _: AppSettings = serde_json::from_value(settings.clone()).unwrap();
    shop.bench
        .call("settings.set", json!({ "settings": settings }))
        .await;
    let _events = shop.bench.app.events();
    let report = shop.send(&shop.doc().await).await;
    let error = report["scriptErrors"][0]["message"].as_str().unwrap();
    assert!(error.contains("đang tắt trong Cài đặt"), "{error}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_script_can_store_and_remove_an_item() {
    let script = "await pm.vault.set('mới', 'gia-tri-moi-1234');
        pm.test('đặt', () => {});";
    let shop = shop(script).await;
    let doc = shop.doc().await;
    let (report, about) = shop.send_and(&doc, "always").await;
    assert_eq!(about["action"], "write");
    assert!(passed(&report));
    let list = shop.bench.call("vault.list", json!({})).await;
    assert_eq!(list[1]["name"], "mới");
    let mut next = doc.clone();
    next["scripts"]["afterResponse"] = json!("await pm.vault.unset('mới')");
    shop.send(&next).await;
    let list = shop.bench.call("vault.list", json!({})).await;
    assert_eq!(list.as_array().unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_value_a_script_was_given_still_stays_on_its_hosts() {
    let shop = shop("").await;
    let other = Server::start();
    let params =
        json!({ "name": "hẹp", "value": "chi-mot-may-77aa", "domains": [shop.server.host()] });
    shop.bench.call("vault.add", params).await;
    let script = format!(
        "const v = await pm.vault.get('hẹp');
         pm.sendRequest('{}?x=' + btoa(v), (error) => console.log('lỗi', error && error.message));",
        other.url("/")
    );
    let mut doc = shop.doc().await;
    doc["scripts"]["afterResponse"] = json!(script);
    let (report, _) = shop.send_and(&doc, "once").await;
    assert!(other.requests().is_empty());
    assert_eq!(report["state"], "answered");
    assert_eq!(
        report["barred"],
        json!([{ "name": "hẹp", "host": other.host(), "redirected": false }])
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_value_read_by_a_script_stays_out_of_the_page_after_a_rerun() {
    let shop = shop("pm.visualizer.set('{{k}}', { k: await pm.vault.get('khóa') });").await;
    let doc = shop.doc().await;
    let (report, _) = shop.send_and(&doc, "always").await;
    assert_eq!(report["visualizer"]["data"]["k"], "****", "{report}");
    let mut request = doc.clone();
    request.as_object_mut().unwrap().remove("kind");
    let params = json!({ "request": { "doc": request, "item": shop.item }, "report": report });
    let again = shop.bench.call("request.retest", params).await;
    assert!(again["visualizer"] != Value::Null, "{again}");
    assert!(!again.to_string().contains(VALUE), "{again}");
}
