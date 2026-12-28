use serde_json::{Value, json};

use crate::support::{Bench, request};

async fn command(bench: &Bench, params: Value) -> (String, Vec<String>) {
    let shown = bench.call("run.command", params).await;
    let gaps = shown["gaps"].as_array().unwrap().iter();
    let kinds = gaps.map(|gap| gap["kind"].as_str().unwrap().to_owned());
    (
        shown["command"].as_str().unwrap().to_owned(),
        kinds.collect(),
    )
}

struct Shop {
    bench: Bench,
    collection: String,
    folder: String,
    first: String,
    second: String,
    environment: String,
}

async fn shop() -> Shop {
    let bench = Bench::new().await;
    let collection = bench
        .add(None, json!({ "kind": "collection", "name": "Đặt hàng" }))
        .await;
    let folder = bench
        .add(
            Some(&collection),
            json!({ "kind": "folder", "name": "Khách cũ" }),
        )
        .await;
    let first = bench
        .add(Some(&folder), request("Xem", "http://a.vn"))
        .await;
    let second = bench
        .add(Some(&folder), request("Xem", "http://b.vn"))
        .await;
    let environment = json!({
        "kind": "environment", "name": "Thử",
        "variables": [
            { "name": "khóa-api", "secret": true },
            { "name": "vùng", "value": "bắc" },
        ],
    });
    let environment = bench.add(None, environment).await;
    Shop {
        bench,
        collection,
        folder,
        first,
        second,
        environment,
    }
}

#[tokio::test]
async fn a_plain_run_is_a_short_command() {
    let Shop {
        bench,
        collection,
        folder,
        environment,
        ..
    } = shop().await;
    let shown = command(&bench, json!({ "targets": [collection], "config": {} })).await;
    assert_eq!(shown, ("s1post run collections/dat-hang".into(), vec![]));

    let params = json!({
        "targets": [folder], "environment": environment, "junit": true,
        "config": { "data": "dữ liệu.csv", "retryTimes": 2, "retryWaitMs": 1500, "stop": "onFailure", "threads": 4 },
    });
    let (command, gaps) = command(&bench, params).await;
    let expected = [
        "s1post run collections/dat-hang",
        "--folder 'Khách cũ'",
        "-d 'dữ liệu.csv'",
        "--bail failure",
        "--retry 2",
        "--retry-delay 1500ms",
        "--threads 4",
        "-e environments/thu.yaml",
        "--env-var khóa-api=\"${KH_A_API:?}\"",
        "--report junit=s1post-junit.xml",
    ];
    assert_eq!(command, expected.join(" \\\n  "));
    assert_eq!(gaps, ["secrets"]);
}

#[tokio::test]
async fn requests_with_the_same_name_are_told_apart() {
    let Shop {
        bench,
        collection,
        first,
        second,
        ..
    } = shop().await;
    let params = json!({ "targets": [collection], "config": { "order": [second, first] } });
    let (command, _) = command(&bench, params).await;
    assert!(command.contains(&format!("-i {second}")), "{command}");
    assert!(command.contains("-i 'Khách cũ/Xem'"), "{command}");
}

#[tokio::test]
async fn an_untouched_saved_run_is_named() {
    let Shop {
        bench,
        collection,
        first,
        environment,
        ..
    } = shop().await;
    let run = json!({
        "name": "Chạy nhanh", "order": [first], "together": [first], "environment": environment,
    });
    let item = bench.call("item.read", json!({ "id": collection })).await;
    let mut doc = item["doc"].clone();
    doc["runs"] = json!([run]);
    let params = json!({ "id": collection, "doc": doc, "revision": item["revision"] });
    bench.call("item.save", params).await;
    let params = json!({ "targets": [collection], "config": run });
    let (named, gaps) = command(&bench, params).await;
    assert_eq!(
        named,
        "s1post run collections/dat-hang --run 'Chạy nhanh' --env-var khóa-api=\"${KH_A_API:?}\""
    );
    assert_eq!(gaps, ["secrets"]);

    let mut changed = run.clone();
    changed["threads"] = json!(2);
    let (spelled, gaps) = command(
        &bench,
        json!({ "targets": [collection], "config": changed }),
    )
    .await;
    assert!(
        !spelled.contains("--run") && spelled.contains("--threads 2"),
        "{spelled}"
    );
    assert_eq!(gaps, ["secrets", "together"]);
}

#[tokio::test]
async fn what_the_command_line_cannot_see_is_said() {
    let Shop {
        bench,
        folder,
        environment,
        ..
    } = shop().await;
    let other = bench
        .add(None, json!({ "kind": "collection", "name": "Kho" }))
        .await;
    let inside = bench.add(Some(&other), request("Đếm", "http://k.vn")).await;
    let value = json!({ "scope": environment, "name": "vùng", "value": "nam", "secret": false });
    bench.call("variables.set", value).await;
    let params = json!({
        "targets": [folder, inside], "environment": environment,
        "config": { "data": "/ngoài/a.csv" },
    });
    let (command, gaps) = command(&bench, params).await;
    assert_eq!(command.matches("s1post run").count(), 2, "{command}");
    assert_eq!(gaps, ["secrets", "localValues", "split", "dataOutside"]);
    assert!(!command.contains("nam"), "{command}");
}

#[tokio::test]
async fn what_another_machine_lacks_is_added_to_the_command_and_said() {
    let bench = Bench::new().await;
    let accounts = json!({ "kind": "collection", "name": "Tài khoản" });
    let accounts = bench.add(None, accounts).await;
    let mut login = request("Đăng nhập", "http://a.vn/vao");
    login["headers"] = json!([
        { "name": "X-Ma", "value": "{{?Mã OTP}}" },
        { "name": "X-Kho", "value": "{{?Kho=HN}}" },
        { "name": "X-Khoa", "value": "{{vault:khóa đăng nhập}}" },
    ]);
    let login = bench.add(Some(&accounts), login).await;
    let orders = json!({ "kind": "collection", "name": "Đơn hàng" });
    let orders = bench.add(None, orders).await;
    let mut look = request("Xem", "http://a.vn/xem");
    look["auth"] = json!({ "type": "loginRequest", "request": login, "path": "$.token" });
    look["scripts"] = json!({ "afterResponse": "await pm.vault.get('khóa script')" });
    bench.add(Some(&orders), look).await;
    let mut upload = request("Tải lên", "http://a.vn/tai");
    upload["auth"] = json!({ "type": "awsv4", "profile": "ci" });
    bench.add(Some(&orders), upload).await;

    let shown = bench
        .call("run.command", json!({ "targets": [orders], "config": {} }))
        .await;
    let line = shown["command"].as_str().unwrap();
    for part in [
        "--answer='Mã OTP'=\"${M__OTP:?}\"",
        "--allow-vault-scripts",
        "--aws-profile ci",
    ] {
        assert!(line.contains(part), "{part}: {line}");
    }
    assert!(!line.contains("Kho="), "{line}");
    let gaps = &shown["gaps"];
    let gap = |kind: &str| {
        let all = gaps.as_array().unwrap();
        all.iter().find(|one| one["kind"] == kind).cloned()
    };
    assert_eq!(
        gap("questions").unwrap(),
        json!({ "kind": "questions", "names": ["Mã OTP"], "variables": ["M__OTP"] })
    );
    assert_eq!(
        gap("vault").unwrap()["names"],
        json!(["khóa script", "khóa đăng nhập"])
    );
    assert!(gap("vaultScripts").is_some(), "{gaps}");
    assert_eq!(gap("aws").unwrap()["profiles"], json!(["ci"]));
}

#[tokio::test]
async fn what_the_command_cannot_carry_over_is_still_said() {
    let bench = Bench::new().await;
    let orders = json!({ "kind": "collection", "name": "Đơn hàng" });
    let orders = bench.add(None, orders).await;
    let mut look = request("Xem", "http://a.vn/xem");
    look["headers"] = json!([{ "name": "X-Kho", "value": "{{?Kho=HN}}" }]);
    look["scripts"] = json!({ "afterResponse": "await pm.vault.get('khóa-' + pm.info.iteration)" });
    bench.add(Some(&orders), look).await;
    let mut pay = request("Trả tiền", "http://a.vn/tra");
    pay["auth"] = json!({ "type": "oauth2", "grant_type": "authorization_code" });
    bench.add(Some(&orders), pay).await;
    let mut ship = request("Giao hàng", "http://a.vn/giao");
    ship["auth"] = json!({ "type": "oauth2", "grant_type": "client_credentials" });
    bench.add(Some(&orders), ship).await;

    let shown = bench
        .call("run.command", json!({ "targets": [orders], "config": {} }))
        .await;
    let gaps = &shown["gaps"];
    let gap = |kind: &str| {
        let all = gaps.as_array().unwrap();
        all.iter().find(|one| one["kind"] == kind).cloned()
    };
    assert_eq!(gap("logins").unwrap()["requests"], json!(["Trả tiền"]));
    // For a question with a default the machine uses it, not what the user just typed in the app.
    assert_eq!(gap("presets").unwrap()["names"], json!(["Kho"]), "{gaps}");
    assert_eq!(
        gap("vault").unwrap(),
        json!({ "kind": "vault", "names": [], "unlisted": true }),
        "{gaps}"
    );
}

async fn gaps_of(bench: &Bench, params: Value) -> (String, Value) {
    let shown = bench.call("run.command", params).await;
    let command = shown["command"].as_str().unwrap().to_owned();
    (command, shown["gaps"].clone())
}

#[tokio::test]
async fn only_what_is_really_sent_counts_as_missing() {
    let bench = Bench::new().await;
    let shop = json!({ "kind": "collection", "name": "Kho",
        "auth": { "type": "bearer", "token": "{{vault:chung}}" },
        "variables": [{ "name": "thừa", "value": "{{vault:không ai dùng}}" }] });
    let shop = bench.add(None, shop).await;
    let mut look = request("Xem", "http://a.vn/xem");
    look["auth"] = json!({ "type": "noauth" });
    look["headers"] = json!([
        { "name": "X", "value": "{{khoa | base64}}" },
        { "name": "Y", "value": "{{vault:đã tắt}} {{?Đã tắt}}", "enabled": false },
    ]);
    bench.add(Some(&shop), look).await;
    let env = json!({ "kind": "environment", "name": "Thử",
        "variables": [{ "name": "khoa", "value": "{{vault:khóa}}", "secret": true }] });
    let env = bench.add(None, env).await;
    let params = json!({ "targets": [shop], "config": {}, "environment": env });
    let (command, gaps) = gaps_of(&bench, params).await;
    // A vault-backed secret variable only needs the vault on the other machine, not another
    // environment variable.
    assert_eq!(
        command,
        "s1post run collections/kho -e environments/thu.yaml"
    );
    let vault = json!([{ "kind": "vault", "names": ["khóa"], "unlisted": false }]);
    assert_eq!(gaps, vault);
}

#[tokio::test]
async fn a_value_only_this_machine_has_does_not_answer_for_the_other() {
    let bench = Bench::new().await;
    let shop = json!({ "kind": "collection", "name": "Kho",
        "variables": [{ "name": "ma", "value": "của collection" }] });
    let shop = bench.add(None, shop).await;
    let mut look = request("Xem", "http://a.vn/xem");
    look["headers"] = json!([{ "name": "X", "value": "{{ma}} {{?user}}" }]);
    bench.add(Some(&shop), look).await;
    let env = json!({ "kind": "environment", "name": "Thử",
        "variables": [{ "name": "ma", "value": "{{?Mã}}" }] });
    let env = bench.add(None, env).await;
    let value = json!({ "scope": env, "name": "ma", "value": "123", "secret": false });
    bench.call("variables.set", value).await;
    let params = json!({ "targets": [shop], "config": {}, "environment": env });
    let (command, _) = gaps_of(&bench, params).await;
    assert!(command.contains("--answer=Mã=\"${M_:?}\""), "{command}");
    // Every machine has USER, so taking that name would send the running machine's user name.
    assert!(
        command.contains("--answer=user=\"${MY_USER:?}\""),
        "{command}"
    );
}

#[tokio::test]
async fn the_old_url_processor_of_the_app_goes_into_the_command() {
    let bench = Bench::new().await;
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Kho" }))
        .await;
    bench
        .add(Some(&shop), request("Xem", "http://a.vn/xem"))
        .await;
    let params = json!({ "targets": [shop], "config": {} });
    let (command, _) = gaps_of(&bench, params.clone()).await;
    assert!(!command.contains("--url-rules"), "{command}");

    let change = json!({ "change": { "send": { "urlRules": "old" } } });
    bench.call("settings.change", change).await;
    let (command, _) = gaps_of(&bench, params).await;
    assert!(command.contains("--url-rules old"), "{command}");
}
