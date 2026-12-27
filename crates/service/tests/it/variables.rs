use std::cell::Cell;

use s1post_service::{AppEvent, ErrorCode};
use serde_json::{Value, json};

use crate::support::{Bench, heard, request};

fn environment(name: &str, variables: Value) -> Value {
    json!({ "kind": "environment", "name": name, "variables": variables })
}

async fn visible(bench: &Bench, params: Value) -> Vec<(String, Value, bool)> {
    let list = bench.call("variables.visible", params).await;
    let row = |row: &Value| {
        (
            format!(
                "{}:{}",
                row["scopeName"].as_str().unwrap(),
                row["name"].as_str().unwrap()
            ),
            row["value"].clone(),
            row["shadowed"].as_bool().unwrap(),
        )
    };
    list.as_array().unwrap().iter().map(row).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn values_of_this_machine_win_and_never_reach_the_files() {
    let bench = Bench::new().await;
    let doc = environment(
        "Thử",
        json!([{ "name": "base", "value": "http://chung.test" }]),
    );
    let id = bench.add(None, doc).await;
    let set = json!({ "scope": id, "name": "base", "value": "http://rieng.test", "secret": false });
    bench.call("variables.set", set).await;
    let seen = visible(&bench, json!({ "environment": id })).await;
    assert_eq!(
        seen,
        [("Thử:base".into(), json!("http://rieng.test"), false)]
    );
    assert!(!bench.files().contains("rieng"));
    let name = json!({ "scope": id, "name": "base" });
    bench.call("variables.forget", name).await;
    let seen = visible(&bench, json!({ "environment": id })).await;
    assert_eq!(seen[0].1, "http://chung.test");
}

#[tokio::test(flavor = "multi_thread")]
async fn many_values_are_set_and_forgotten_with_one_notice() {
    let bench = Bench::new().await;
    let variables =
        json!([{ "name": "base", "value": "chung" }, { "name": "cổng", "value": "80" }]);
    let id = bench.add(None, environment("Thử", variables)).await;
    let mut events = bench.app.events();
    let values = json!([
        // Script đã xóa biến này: hoàn tác phải trả lại đúng như thế, không phải giá trị trống.
        { "name": "base", "value": null, "removed": true },
        { "name": "cổng", "value": 81, "removed": false },
    ]);
    let set = json!({ "scope": id, "values": values });
    bench.call("variables.setAll", set).await;
    let local = bench.call("variables.local", json!({ "scope": id })).await;
    assert_eq!(local[0]["removed"], true);
    assert_eq!(local[1]["value"], 81);
    let seen = visible(&bench, json!({ "environment": id })).await;
    assert_eq!(seen.len(), 1);

    let names = json!({ "scope": id, "names": ["base", "cổng"] });
    bench.call("variables.forgetAll", names).await;
    let local = bench.call("variables.local", json!({ "scope": id })).await;
    assert_eq!(local, json!([]));
    bench.add(None, environment("Mốc", json!([]))).await;
    let notices = Cell::new(0);
    heard(&mut events, |event| {
        let is_notice = matches!(event, AppEvent::ValuesChanged { .. });
        notices.set(notices.get() + usize::from(is_notice));
        matches!(event, AppEvent::ItemsChanged { .. })
    })
    .await;
    assert_eq!(notices.get(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_secret_is_only_shown_when_asked_for() {
    let bench = Bench::new().await;
    let doc = environment("Thật", json!([{ "name": "khoa", "secret": true }]));
    let id = bench.add(None, doc).await;
    let name = json!({ "scope": id, "name": "khoa" });
    assert_eq!(
        bench.call("variables.reveal", name.clone()).await,
        Value::Null
    );
    let set = json!({ "scope": id, "name": "khoa", "value": "rat-kin", "secret": true });
    bench.call("variables.set", set).await;

    let bench = bench.restart().await;
    let list = bench
        .call("variables.visible", json!({ "environment": id }))
        .await;
    assert_eq!(list[0]["secret"], true);
    let local = bench.call("variables.local", json!({ "scope": id })).await;
    assert_eq!(
        local,
        json!([{ "name": "khoa", "value": null, "secret": true, "removed": false }])
    );
    assert!(!list.to_string().contains("rat-kin"));
    assert!(!bench.files().contains("rat-kin"));
    let database = std::fs::read(bench.data_dir().join("s1post.db")).unwrap();
    let found = database.windows(7).any(|part| part == b"rat-kin");
    assert!(
        !found,
        "giá trị bí mật phải được mã hóa trong cơ sở dữ liệu"
    );
    assert_eq!(bench.call("variables.reveal", name).await, "rat-kin");
}

#[tokio::test(flavor = "multi_thread")]
async fn turning_a_variable_into_a_secret_drops_its_plain_value() {
    let bench = Bench::new().await;
    let doc = environment("Thật", json!([{ "name": "khoa" }]));
    let id = bench.add(None, doc).await;
    let set = |value: &str, secret: bool| json!({ "scope": id, "name": "khoa", "value": value, "secret": secret });
    bench.call("variables.set", set("lo", false)).await;
    bench.call("variables.set", set("kin", true)).await;
    let local = bench.call("variables.local", json!({ "scope": id })).await;
    assert_eq!(local.as_array().unwrap().len(), 1);
    assert_eq!(local[0]["secret"], true);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_kept_value_is_usable_at_once() {
    let bench = Bench::new().await;
    let doc = environment(
        "Thật",
        json!([
            { "name": "khoa", "value": "lo-trong-file" },
            { "name": "tat", "value": "cu", "enabled": false },
        ]),
    );
    let id = bench.add(None, doc).await;
    let keep = |scope: &str, name: &str, secret: bool| json!({ "scope": scope, "name": name, "value": "rat-kin", "secret": secret });
    for scope in [id.as_str(), "globals"] {
        bench
            .call("variables.keep", keep(scope, "khoa", true))
            .await;
        bench.call("variables.keep", keep(scope, "moi", true)).await;
        // Đang là bí mật thì vẫn là bí mật, dù nơi gọi không nói vậy.
        bench
            .call("variables.keep", keep(scope, "moi", false))
            .await;
        bench
            .call("variables.keep", keep(scope, "tat", false))
            .await;
    }
    for params in [json!({ "environment": id }), json!({})] {
        let list = bench.call("variables.visible", params).await;
        let find = |name: &str| {
            let mut all = list.as_array().unwrap().iter();
            all.find(|one| one["name"] == name).unwrap().clone()
        };
        assert_eq!(find("khoa")["secret"], true);
        assert_eq!(find("moi")["secret"], true);
        assert_eq!(find("tat")["value"], "rat-kin");
    }
    let name = json!({ "scope": id, "name": "khoa" });
    assert_eq!(bench.call("variables.reveal", name).await, "rat-kin");
    assert!(!bench.files().contains("rat-kin"));
    assert!(!bench.files().contains("lo-trong-file"));
}

#[tokio::test(flavor = "multi_thread")]
async fn visible_variables_come_in_order_of_priority() {
    let bench = Bench::new().await;
    let doc = json!({
        "kind": "collection", "name": "Cửa hàng",
        "variables": [{ "name": "base", "value": "c" }, { "name": "tat", "value": "x", "enabled": false }],
    });
    let shop = bench.add(None, doc).await;
    let id = bench.add(Some(&shop), request("Xem", "{{base}}")).await;
    let root = bench
        .add(
            None,
            environment(
                "Gốc",
                json!([{ "name": "base", "value": "g" }, { "name": "cong", "value": 1 }]),
            ),
        )
        .await;
    let mut child = environment("Con", json!([{ "name": "base", "value": "e" }]));
    child["extends"] = json!(root);
    let child = bench.add(None, child).await;
    let set = json!({ "scope": "globals", "name": "cong", "value": 9, "secret": false });
    bench.call("variables.set", set).await;

    let seen = visible(&bench, json!({ "item": id, "environment": child })).await;
    let names: Vec<_> = seen
        .iter()
        .map(|(name, value, shadowed)| (name.as_str(), value.clone(), *shadowed))
        .collect();
    assert_eq!(names[0], ("Con:base", json!("e"), false));
    assert_eq!(names[1], ("Gốc:base", json!("g"), true));
    assert_eq!(names[2], ("Gốc:cong", json!(1), false));
    assert_eq!(names[3], ("Cửa hàng:base", json!("c"), true));
    assert!(names[4].0.ends_with(":cong") && names[4].2);
    assert_eq!(names.len(), 5);
}

#[tokio::test(flavor = "multi_thread")]
async fn only_places_that_hold_variables_accept_values() {
    let bench = Bench::new().await;
    let shop = bench
        .add(None, json!({ "kind": "collection", "name": "Cửa hàng" }))
        .await;
    let id = bench
        .add(Some(&shop), request("Xem", "http://a.test"))
        .await;
    let set = |scope: &str| json!({ "scope": scope, "name": "a", "value": 1, "secret": false });
    let error = bench.fails("variables.set", set(&id)).await;
    assert_eq!(error.code, ErrorCode::Refused);
    let error = bench.fails("variables.set", set("khong-co")).await;
    assert_eq!(error.code, ErrorCode::NotFound);
    bench.call("variables.set", set(&shop)).await;
    bench.call("variables.set", set("globals")).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn dynamic_variables_are_listed_with_their_meaning() {
    let bench = Bench::new().await;
    let list = bench.call("variables.dynamic", json!({})).await;
    let list = list.as_array().unwrap();
    let guid = list.iter().find(|one| one["name"] == "$guid").unwrap();
    assert_eq!(guid["about"], "UUID v4");
    assert!(list.len() > 100, "{}", list.len());
}
