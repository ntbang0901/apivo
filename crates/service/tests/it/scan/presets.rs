//! Header presets are in `s1post.yaml`, not tree items, but keys in them still go to Git.

use serde_json::{Value, json};

use super::{at, collection, keep_in_variable, key, run_scan, values, with_key};
use crate::support::Bench;

const PASSWORD: &str = "Ong-Vang_91x";

fn preset(name: &str, header: &str, value: &str) -> Value {
    json!({ "preset": {
        "id": "",
        "name": name,
        "headers": [{ "name": "Accept", "value": "text/html" }, { "name": header, "value": value }],
    } })
}

#[tokio::test(flavor = "multi_thread")]
async fn a_scan_of_the_workspace_reads_the_header_presets() {
    let bench = Bench::new().await;
    // Only the header name shows it is a password.
    bench
        .call("presets.save", preset("Kênh web", "X-Api-Key", PASSWORD))
        .await;
    let done = run_scan(&bench).await;
    assert_eq!(done["places"], 1, "{done}");
    let found = values(&bench).await;
    let place = bench
        .call("scan.places", json!({ "key": found[0]["key"] }))
        .await;
    let [one] = place.as_array().unwrap().as_slice() else {
        panic!("{place}");
    };
    assert_eq!(
        (&one["item"], &one["name"], &one["field"], &one["pointer"]),
        (
            &json!("s1post.yaml"),
            &json!("Kênh web"),
            &json!("X-Api-Key"),
            &json!("")
        )
    );
    assert!(!place.to_string().contains(PASSWORD));

    let ignored = json!({ "keys": [found[0]["key"]], "status": "ignored", "reason": "thử" });
    bench.call("scan.mark", ignored).await;
    assert_eq!(run_scan(&bench).await["places"], 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_preset_about_to_be_committed_is_checked_by_the_names_of_its_headers() {
    let kit = crate::git::Kit::new().await;
    kit.committed().await;
    kit.bench
        .call("presets.save", preset("Kênh web", "X-Api-Key", PASSWORD))
        .await;
    let keys = json!({ "keys": ["s1post.yaml"] });
    let found = kit.bench.call("scan.commit", keys.clone()).await;
    let [one] = found["findings"].as_array().unwrap().as_slice() else {
        panic!("{found}");
    };
    assert_eq!(
        (&one["item"], &one["field"], &one["rule"]),
        (&json!("s1post.yaml"), &json!("X-Api-Key"), &json!("field"))
    );
    let from = one["from"].as_u64().unwrap() as usize;
    kit.bench
        .call(
            "scan.ignore",
            json!({ "items": [], "places": [at("s1post.yaml", "", from)] }),
        )
        .await;
    let found = kit.bench.call("scan.commit", keys).await;
    assert_eq!(found["findings"], json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_blocked_workspace_takes_no_new_secret_in_a_preset() {
    let bench = Bench::new().await;
    let saved = bench
        .call("presets.save", preset("Cũ", "X-Api-Key", PASSWORD))
        .await;
    bench.call("scan.setMode", json!({ "mode": "block" })).await;
    let error = bench
        .fails("presets.save", preset("Mới", "X-Api-Key", PASSWORD))
        .await;
    assert!(error.message.contains("Exposed secrets"), "{error:?}");
    bench
        .call("presets.save", preset("Mới", "X-Api-Key", "{{khóa}}"))
        .await;

    // A preset already holding a secret can still be renamed, and restored after deleting by
    // mistake.
    let mut renamed = saved[0].clone();
    renamed["name"] = json!("Cũ hơn");
    bench
        .call("presets.save", json!({ "preset": renamed }))
        .await;
    let removed = bench
        .call("presets.remove", json!({ "id": renamed["id"] }))
        .await;
    bench.call("presets.save", removed).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn keeping_a_key_says_which_preset_still_writes_it_out() {
    let bench = Bench::new().await;
    let group = collection(&bench).await;
    let id = bench.add(Some(&group), with_key("Sách")).await;
    let value = format!("token {}", key());
    bench
        .call("presets.save", preset("Kênh web", "Authorization", &value))
        .await;
    run_scan(&bench).await;
    let moved = keep_in_variable(&bench, json!([]), json!([at(&id, "/headers/0/value", 6)])).await;
    assert_eq!(moved["left"][0]["name"], "Kênh web", "{moved}");
    // A preset still holding the key does not count as moved.
    let found = values(&bench).await;
    assert_eq!(
        (&found[0]["status"], &found[0]["places"]),
        (&json!("new"), &json!(1))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_password_of_a_collections_own_proxy_is_found_and_moved() {
    let bench = Bench::new().await;
    let doc = json!({
        "kind": "collection",
        "name": "Kho sách",
        "settings": { "proxy": {
            "mode": "custom", "url": "http://proxy.vn:8080", "username": "an", "password": PASSWORD,
        } },
    });
    let id = bench.add(None, doc).await;
    let found = super::check(&bench, json!([{ "id": id }])).await;
    assert_eq!(found[0]["pointer"], "/settings/proxy/password", "{found:?}");
    let plain = async |format: &str| {
        let plan = bench.call("export.plan", json!({ "format": format })).await;
        plan["plain"].clone()
    };
    assert_eq!(plain("s1post").await[0]["part"], "proxy");
    // These forms have no place for a proxy, so there is nothing to leak.
    assert_eq!(plain("postman").await, json!([]));
    assert_eq!(plain("http").await, json!([]));
    let moved = keep_in_variable(
        &bench,
        json!([]),
        json!([at(&id, "/settings/proxy/password", 0)]),
    )
    .await;
    assert_eq!(moved["left"], json!([]), "{moved}");
    let saved = super::read(&bench, &id).await;
    assert_eq!(saved["settings"]["proxy"]["password"], "{{password}}");
}
