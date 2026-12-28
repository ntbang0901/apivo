//! Scripts using the vault: an unattended run goes only when that script is always allowed, and
//! never sends halfway otherwise.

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

    // Running by hand asks, and "always allow" is enough for scheduled runs.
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

    // Allowed but with the vault locked, nothing is sent either.
    let password = json!({ "password": "mật khẩu két đủ dài" });
    bench.call("vault.setPassword", password).await;
    bench.call("vault.lock", json!({})).await;
    bench.app.tick(first + 2 * MINUTE).await.unwrap();
    assert_eq!(outcomes(&bench, &id).await.last().unwrap(), "blocked");
    assert_eq!(server.requests().len(), 2);

    // Letting the monitor keep a copy, as the block suggests, lets the script read again.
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

/// A machine that never opens the app has no "Always allow" box, so permission needs another way.
#[tokio::test(flavor = "multi_thread")]
async fn scripts_can_be_read_and_allowed_where_nobody_can_be_asked() {
    let server = Server::start();
    let bench = Bench::new().await;
    let item = json!({ "name": "ma-kho", "value": "gia-tri-thu-4821" });
    bench.call("vault.add", item).await;
    let doc = json!({ "kind": "collection", "name": "Kho" });
    let shop = bench.add(None, doc).await;
    let script = "pm.request.headers.add({ key: 'X-Ma', value: await pm.vault.get('ma-kho') });";
    let mut asking = request("Hỏi kho", server.url("/kho"));
    asking["scripts"] = json!({ "beforeRequest": script });
    bench.add(Some(&shop), asking).await;
    let schedule = json!({ "cron": "* * * * *", "timezone": "UTC" });
    let doc = json!({ "name": "Đêm", "targets": [shop], "schedule": schedule });
    let id = bench.call("monitor.save", json!({ "doc": doc })).await["id"].clone();
    let first = (now() / MINUTE + 1) * MINUTE + 1000;

    let found = bench
        .call("monitor.vaultScripts", json!({ "id": id }))
        .await;

    assert_eq!(found.as_array().unwrap().len(), 1, "{found}");
    assert_eq!(found[0]["place"], "Hỏi kho");
    assert_eq!(found[0]["names"], json!(["ma-kho"]));
    assert_eq!(found[0]["source"], script);
    assert_eq!(found[0]["allowed"], false);

    // Allow only the exact text the user read: other text gets nothing.
    let unseen = json!({ "id": id, "sources": [script, "pm.vault.get('ma-kho')"] });
    bench.fails("monitor.allowScripts", unseen).await;
    bench.app.tick(first).await.unwrap();
    assert_eq!(outcomes(&bench, &id).await, ["blocked"]);

    let seen = json!({ "id": id, "sources": [script] });
    bench.call("monitor.allowScripts", seen).await;
    bench.app.tick(first + MINUTE).await.unwrap();

    assert_eq!(outcomes(&bench, &id).await, ["blocked", "passed"]);
    assert_eq!(
        server.requests()[0].header("x-ma"),
        Some("gia-tri-thu-4821")
    );
    let found = bench
        .call("monitor.vaultScripts", json!({ "id": id }))
        .await;
    assert_eq!(found[0]["allowed"], true);

    // Revoking blocks again.
    let grant = json!({ "workspace": bench.workspace, "owner": found[0]["owner"] });
    bench.call("vault.revoke", grant).await;
    bench.app.tick(first + 2 * MINUTE).await.unwrap();
    assert_eq!(outcomes(&bench, &id).await.last().unwrap(), "blocked");

    // With the setting forbidding scripts from the vault nothing can allow it.
    let never = json!({ "change": { "vault": { "scripts": "never" } } });
    bench.call("settings.change", never).await;
    let seen = json!({ "id": id, "sources": [script] });
    bench.fails("monitor.allowScripts", seen).await;
    assert_eq!(server.requests().len(), 1);
}
