//! File v5: cây lồng nhau trong YAML, đổi về danh sách phần tử kiểu v4.

use serde_json::{Map, Value, json};

use crate::foreign::{field_of, list_of};

pub(super) fn resources(document: &Value, kind: &str) -> Vec<Value> {
    let mut found = vec![];
    let workspace = id_of(document, "wrk", 0);
    let scope = match kind {
        kind if kind.starts_with("environment.") => "environment",
        kind if kind.starts_with("mock.") => "mock-server",
        _ => "collection",
    };
    found.push(json!({
        "_type": "workspace",
        "_id": workspace,
        "name": field_of(document, "name"),
        "description": field_of(&document["meta"], "description"),
        "scope": scope,
        "headers": document["headers"].clone(),
        "authentication": document["authentication"].clone(),
        "preRequestScript": document["scripts"]["preRequest"].clone(),
        "afterResponseScript": document["scripts"]["afterResponse"].clone(),
    }));
    let spec = &document["spec"]["contents"];
    if !spec.is_null() {
        found.push(json!({ "_type": "api_spec", "parentId": workspace, "contents": spec }));
    }
    for suite in list_of(document, "testSuites") {
        for test in list_of(suite, "tests") {
            found
                .push(json!({ "_type": "unit_test", "parentId": workspace, "name": test["name"] }));
        }
    }
    let mut next = 0;
    items(
        list_of(document, "collection"),
        &workspace,
        &mut next,
        &mut found,
    );
    let environments = &document["environments"];
    if environments.is_object() {
        let base = id_of(environments, "env", 1);
        found.push(environment(environments, &base, &workspace));
        for (index, sub) in list_of(environments, "subEnvironments").iter().enumerate() {
            let id = id_of(sub, "env", index + 2);
            found.push(environment(sub, &id, &base));
        }
    }
    if let Some(jar) = document.get("cookieJar") {
        found.push(json!({
            "_type": "cookie_jar", "_id": "jar", "parentId": workspace,
            "cookies": jar["cookies"].clone(),
        }));
    }
    found
}

/// File viết tay có thể thiếu `meta.id`, nên tự đặt một ID không trùng.
fn id_of(value: &Value, prefix: &str, index: usize) -> String {
    let id = field_of(&value["meta"], "id");
    match id.as_str() {
        "" => format!("{prefix}_{}_{index}", field_of(value, "name")),
        _ => id,
    }
}

fn environment(value: &Value, id: &str, parent: &str) -> Value {
    let mut map = value.as_object().cloned().unwrap_or_default();
    map.remove("subEnvironments");
    map.insert("_type".into(), "environment".into());
    map.insert("_id".into(), id.into());
    map.insert("parentId".into(), parent.into());
    map.into()
}

fn items(list: &[Value], parent: &str, next: &mut usize, found: &mut Vec<Value>) {
    for item in list {
        let Value::Object(map) = item else {
            continue;
        };
        *next += 1;
        let mut map: Map<String, Value> = map.clone();
        let meta = map.remove("meta").unwrap_or_default();
        let is_group = map.contains_key("children") || !map.contains_key("url");
        let url = field_of(item, "url");
        let id = field_of(&meta, "id");
        // An address written with variables does not tell the protocol, but the ID does.
        let is_socket =
            id.starts_with("ws-req") || url.starts_with("ws://") || url.starts_with("wss://");
        let kind = if is_group {
            "request_group"
        } else if is_socket {
            "websocket_request"
        } else if map.contains_key("protoFileId") || map.contains_key("protoMethodName") {
            "grpc_request"
        } else {
            "request"
        };
        let id = match id.as_str() {
            "" => format!("item_{next}"),
            _ => id,
        };
        let children = map.remove("children");
        if let Some(scripts) = map.remove("scripts") {
            map.insert("preRequestScript".into(), scripts["preRequest"].clone());
            map.insert(
                "afterResponseScript".into(),
                scripts["afterResponse"].clone(),
            );
        }
        if let Some(settings) = map.remove("settings") {
            let cookies = &settings["cookies"];
            map.insert("settingSendCookies".into(), cookies["send"].clone());
            map.insert("settingStoreCookies".into(), cookies["store"].clone());
            map.insert("settingEncodeUrl".into(), settings["encodeUrl"].clone());
            map.insert(
                "settingFollowRedirects".into(),
                settings["followRedirects"].clone(),
            );
            map.insert(
                "renderRequestBody".into(),
                settings["renderRequestBody"].clone(),
            );
        }
        map.insert("_type".into(), kind.into());
        map.insert("_id".into(), id.clone().into());
        map.insert("parentId".into(), parent.into());
        map.insert("metaSortKey".into(), meta["sortKey"].clone());
        map.insert("description".into(), meta["description"].clone());
        found.push(map.into());
        if let Some(Value::Array(children)) = children {
            items(&children, &id, next, found);
        }
    }
}
