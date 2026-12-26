mod support;

use serde_json::{Value, json};

use support::{Bench, request};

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
        "--env-var khóa-api=\"$KH_A_API\"",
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
        "s1post run collections/dat-hang --run 'Chạy nhanh' --env-var khóa-api=\"$KH_A_API\""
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
