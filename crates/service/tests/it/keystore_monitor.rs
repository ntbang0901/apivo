//! Monitor chạy một mình với mục lấy từ kho ngoài: lấy được thì gửi, không thì chặn từ đầu và nói rõ vì
//! sao, không bao giờ chờ một người không có mặt.

use s1post_local::now;
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};

use crate::{
    keystore::{VALUE, connect, link, reads, vault_server},
    support::{Bench, leaks::assert_not_on_disk, request},
};

const MINUTE: i64 = 60_000;
const PASSWORD: &str = "mật khẩu két đủ dài";

struct Night {
    bench: Bench,
    server: Server,
    id: Value,
    at: i64,
}

impl Night {
    /// Một monitor gửi "Khóa prod" mỗi phút.
    async fn new(bench: Bench) -> Self {
        let server = Server::start();
        let shop = bench
            .add(None, json!({ "kind": "collection", "name": "Kho" }))
            .await;
        let mut doc = request("Hỏi kho", server.url("/kho"));
        doc["headers"] = json!([{ "name": "X-Khoa", "value": "{{vault:Khóa prod}}" }]);
        bench.add(Some(&shop), doc).await;
        let schedule = json!({ "cron": "* * * * *", "timezone": "UTC" });
        let doc = json!({ "name": "Đêm", "targets": [shop], "schedule": schedule });
        let id = bench.call("monitor.save", json!({ "doc": doc })).await["id"].clone();
        Self {
            bench,
            server,
            id,
            at: (now() / MINUTE + 1) * MINUTE + 1000,
        }
    }

    /// Chạy lượt kế tiếp, trả về kết quả và ghi chú của nó.
    async fn tick(&mut self) -> (String, String) {
        self.bench.app.tick(self.at).await.unwrap();
        self.at += MINUTE;
        let points = self.call("monitor.points").await;
        let text = |key: &str| points[0][key].as_str().unwrap().to_owned();
        (text("outcome"), text("note"))
    }

    async fn call(&self, method: &str) -> Value {
        self.bench.call(method, json!({ "id": self.id })).await
    }

    async fn problems(&self) -> Vec<(String, String)> {
        let found = self.call("monitor.check").await;
        let text = |value: &Value| value.as_str().unwrap().to_owned();
        let all = found.as_array().unwrap().iter();
        all.map(|one| (text(&one["kind"]), text(&one["text"])))
            .collect()
    }
}

async fn lock(bench: &Bench) {
    let password = json!({ "password": PASSWORD });
    bench.call("vault.setPassword", password).await;
    bench.call("vault.lock", json!({})).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_scheduled_run_fetches_the_value_and_a_locked_vault_blocks_it() {
    let store_server = vault_server(&[VALUE]);
    let bench = Bench::new().await;
    let store = connect(&bench, &store_server.url(""), json!({ "method": "token" })).await;
    link(&bench, &store, "Khóa prod", json!({})).await;
    let mut night = Night::new(bench).await;
    assert_eq!(night.problems().await, []);
    let ran = night.tick().await;
    assert_eq!(ran.0, "passed", "{ran:?}");
    assert_eq!(night.server.requests()[0].header("x-khoa"), Some(VALUE));
    assert_not_on_disk(night.bench.dir(), VALUE);

    // Bản chép riêng cho monitor là giá trị nằm lại trên đĩa, nên mục từ kho ngoài không có.
    let allow = json!({ "id": night.id, "names": ["Khóa prod"] });
    let error = night.bench.fails("monitor.allowVault", allow).await;
    assert!(
        error.message.contains("external store"),
        "{}",
        error.message
    );

    lock(&night.bench).await;
    let (outcome, note) = night.tick().await;
    assert_eq!(outcome, "blocked");
    assert!(note.contains("the vault is locked"), "{note}");
    let problems = night.problems().await;
    assert_eq!(problems[0].0, "keystore", "{problems:?}");
    assert_eq!(night.server.requests().len(), 1);
    assert_eq!(reads(&store_server), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_store_that_needs_a_person_blocks_the_run_before_anything_is_sent() {
    let store_server = vault_server(&[VALUE]);
    let bench = Bench::new().await;
    let auth = json!({ "method": "password", "engine": "userpass", "username": "an" });
    let store = connect(&bench, &store_server.url(""), auth).await;
    link(&bench, &store, "Khóa prod", json!({})).await;
    let mut night = Night::new(bench).await;
    let (outcome, note) = night.tick().await;
    assert_eq!(outcome, "blocked");
    assert!(note.contains("\"Vault công ty\" is signed out"), "{note}");

    night
        .bench
        .call("keystore.remove", json!({ "id": store }))
        .await;
    let (outcome, note) = night.tick().await;
    assert_eq!(outcome, "blocked");
    assert!(note.contains("deleted"), "{note}");
    assert!(night.server.requests().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_token_that_dies_during_the_run_is_told_without_waiting_for_anyone() {
    let store_server = Server::start();
    for path in [
        "/v1/sys/internal/ui/mounts/secret/app/prod",
        "/v1/secret/data/app/prod",
        "/v1/auth/token/lookup-self",
    ] {
        store_server.reply(path, Reply::new(403));
    }
    let bench = Bench::new().await;
    let store = connect(&bench, &store_server.url(""), json!({ "method": "token" })).await;
    let place = json!({ "place": "kv2:secret:app/prod#password" });
    link(&bench, &store, "Khóa prod", place).await;
    // Có cửa sổ đang mở thì cũng không hỏi nó.
    let _window = bench.app.events();
    let mut night = Night::new(bench).await;
    let (outcome, note) = night.tick().await;
    assert_eq!(outcome, "blocked", "{note}");
    assert!(note.contains("is signed out"), "{note}");
    assert!(night.server.requests().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn approval_on_screen_is_not_asked_when_nobody_is_there() {
    let bench = Bench::new().await;
    let config = json!({ "kind": "onePassword", "signIn": "app" });
    let params = json!({ "name": "1Password", "config": config, "credentials": {} });
    let store = bench.call("keystore.add", params).await["id"].clone();
    let place = json!({ "place": "op://Rieng/Kho/mat-khau" });
    link(&bench, store.as_str().unwrap(), "Khóa prod", place).await;
    let mut night = Night::new(bench).await;
    let (outcome, note) = night.tick().await;
    assert_eq!(outcome, "blocked");
    assert!(note.contains("service account"), "{note}");
}

#[tokio::test(flavor = "multi_thread")]
async fn linking_an_item_drops_the_copy_a_monitor_kept() {
    let store_server = vault_server(&[VALUE]);
    let bench = Bench::new().await;
    let item = json!({ "name": "Khóa prod", "value": "gia-tri-cu-1b2c" });
    let item = bench.call("vault.add", item).await["id"].clone();
    let night = Night::new(bench).await;
    let bench = &night.bench;
    let allow = json!({ "id": night.id, "names": ["Khóa prod"] });
    bench.call("monitor.allowVault", allow).await;
    let copies = night.call("monitor.read").await["vaultCopies"].clone();
    assert_eq!(copies, json!(["Khóa prod"]));

    let store = connect(bench, &store_server.url(""), json!({ "method": "token" })).await;
    link(bench, &store, "Khóa prod", json!({ "id": item })).await;
    let copies = night.call("monitor.read").await["vaultCopies"].clone();
    assert_eq!(copies, json!([]));
}
