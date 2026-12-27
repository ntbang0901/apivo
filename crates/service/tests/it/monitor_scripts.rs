//! Script dùng két: lượt không người canh chỉ chạy khi script đó đã được luôn cho phép, và không gửi
//! nửa chừng khi chưa.

use s1post_local::now;
use s1post_service::AppEvent;
use s1post_testkit::Server;
use serde_json::{Value, json};

use crate::support::{Bench, heard, request};

const MINUTE: i64 = 60_000;

async fn outcomes(bench: &Bench, id: &Value) -> Vec<String> {
    let found = bench.call("monitor.points", json!({ "id": id })).await;
    let points = found.as_array().unwrap().iter().rev();
    points
        .map(|point| point["outcome"].as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_sent_until_the_script_may_read_the_vault() {
    let server = Server::start();
    let bench = Bench::new().await;
    let item = json!({ "name": "ma-kho", "value": "gia-tri-thu-4821" });
    bench.call("vault.add", item).await;
    let doc = json!({ "kind": "collection", "name": "Kho" });
    let shop = bench.add(None, doc).await;
    let mut asking = request("Hỏi kho", server.url("/kho"));
    asking["scripts"] = json!({ "beforeRequest":
        "pm.request.headers.add({ key: 'X-Ma', value: await pm.vault.get('ma-kho') });" });
    bench.add(Some(&shop), asking).await;
    let schedule = json!({ "cron": "* * * * *", "timezone": "UTC" });
    let doc = json!({ "name": "Đêm", "targets": [shop], "schedule": schedule });
    let id = bench.call("monitor.save", json!({ "doc": doc })).await["id"].clone();
    let first = (now() / MINUTE + 1) * MINUTE + 1000;

    bench.app.tick(first).await.unwrap();

    assert_eq!(outcomes(&bench, &id).await, ["blocked"]);
    assert!(server.requests().is_empty(), "{}", server.trail());

    // Chạy tay thì được hỏi, và "luôn cho phép" là đủ cho các lượt theo giờ.
    let mut events = bench.app.events();
    bench.call("monitor.run", json!({ "id": id })).await;
    let asked = |event: &AppEvent| matches!(event, AppEvent::Asked { .. });
    let AppEvent::Asked { ask } = heard(&mut events, asked).await else {
        unreachable!()
    };
    let answer = json!({ "id": ask.id, "answer": "always" });
    bench.call("asks.answer", answer).await;
    let ran = |event: &AppEvent| matches!(event, AppEvent::MonitorRan { .. });
    heard(&mut events, ran).await;

    bench.app.tick(first + MINUTE).await.unwrap();
    assert_eq!(outcomes(&bench, &id).await, ["blocked", "passed", "passed"]);
    let sent = server.requests();
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[1].header("x-ma"), Some("gia-tri-thu-4821"));

    // Được phép rồi mà két khóa thì cũng không gửi.
    let password = json!({ "password": "mật khẩu két đủ dài" });
    bench.call("vault.setPassword", password).await;
    bench.call("vault.lock", json!({})).await;
    bench.app.tick(first + 2 * MINUTE).await.unwrap();
    assert_eq!(outcomes(&bench, &id).await.last().unwrap(), "blocked");
    assert_eq!(server.requests().len(), 2);

    // Cho monitor giữ một bản, đúng như câu chặn gợi ý, thì script đọc được lại.
    let unlock = json!({ "words": "mật khẩu két đủ dài", "recovery": false });
    bench.call("vault.unlock", unlock).await;
    let allow = json!({ "id": id, "names": ["ma-kho"] });
    bench.call("monitor.allowVault", allow).await;
    bench.call("vault.lock", json!({})).await;
    bench.app.tick(first + 3 * MINUTE).await.unwrap();
    assert_eq!(outcomes(&bench, &id).await.last().unwrap(), "passed");
    assert_eq!(
        server.requests()[2].header("x-ma"),
        Some("gia-tri-thu-4821")
    );
}
