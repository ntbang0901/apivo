//! Đổi collection v1 sang hình dạng v2.1, theo schema công khai của v1. Từ đó trở đi hai đời đi chung
//! một đường.

use std::collections::{HashMap, HashSet};

use serde_json::{Map, Value, json};

type Object = Map<String, Value>;

/// Khóa có cùng nghĩa ở cả hai đời, của collection, folder và request.
const SHARED: [&str; 4] = ["id", "name", "description", "protocolProfileBehavior"];

pub(super) fn upgrade(collection: &Value) -> Value {
    let list = |key: &str| {
        let items = collection.get(key).and_then(Value::as_array);
        items.into_iter().flatten().filter_map(Value::as_object)
    };
    let mut source = V1 {
        folders: list("folders").map(|one| (id_of(one), one)).collect(),
        requests: list("requests").map(|one| (id_of(one), one)).collect(),
        owned: HashMap::new(),
        placed: HashSet::new(),
    };
    for request in list("requests") {
        if let Some(folder) = request.get("folder").and_then(Value::as_str) {
            source.owned.entry(folder).or_default().push(request);
        }
    }
    let empty = Object::new();
    let root = collection.as_object().unwrap_or(&empty);
    let mut items = source.children(root);
    // File cũ có folder và request không nằm trong danh sách thứ tự nào. Chúng vẫn phải có mặt.
    for folder in list("folders") {
        items.extend(source.folder(folder));
    }
    for request in list("requests") {
        items.extend(source.request(request));
    }
    let mut map = shared(root);
    let mut info = Object::new();
    for (from, to) in [
        ("id", "_postman_id"),
        ("name", "name"),
        ("description", "description"),
    ] {
        if let Some(value) = map.shift_remove(from) {
            info.insert(to.into(), value);
        }
    }
    map.insert("info".into(), info.into());
    map.insert("item".into(), items.into());
    if let Some(variables) = present(root, "variables") {
        map.insert("variable".into(), variables.clone());
    }
    Value::Object(map)
}

struct V1<'a> {
    folders: HashMap<String, &'a Object>,
    requests: HashMap<String, &'a Object>,
    /// Request của từng folder theo khóa `folder` của chính request.
    owned: HashMap<&'a str, Vec<&'a Object>>,
    /// Phần tử đã có chỗ, để file có vòng lặp hay ghi trùng không làm nó xuất hiện hai lần.
    placed: HashSet<String>,
}

impl<'a> V1<'a> {
    /// Folder đứng trước request, như thứ tự Postman hiện trên màn hình.
    fn children(&mut self, parent: &Object) -> Vec<Value> {
        let mut items = vec![];
        for id in ids(parent, "folders_order") {
            if let Some(folder) = self.folders.get(&id).copied() {
                items.extend(self.folder(folder));
            }
        }
        for id in ids(parent, "order") {
            if let Some(request) = self.requests.get(&id).copied() {
                items.extend(self.request(request));
            }
        }
        items
    }

    fn folder(&mut self, folder: &'a Object) -> Option<Value> {
        let id = id_of(folder);
        if !self.placed.insert(format!("folder {id}")) {
            return None;
        }
        let mut items = self.children(folder);
        // Có file chỉ ghi folder của request ở chính request đó.
        let own = self.owned.remove(id.as_str()).unwrap_or_default();
        items.extend(own.into_iter().filter_map(|request| self.request(request)));
        let mut map = shared(folder);
        map.insert("item".into(), items.into());
        if let Some(variables) = present(folder, "variables") {
            map.insert("variable".into(), variables.clone());
        }
        Some(Value::Object(map))
    }

    fn request(&mut self, request: &'a Object) -> Option<Value> {
        if !self.placed.insert(format!("request {}", id_of(request))) {
            return None;
        }
        let mut map = shared(request);
        let mut sent = sent(request);
        for key in ["auth", "description"] {
            if let Some(value) = map.shift_remove(key) {
                sent.insert(key.into(), value);
            }
        }
        map.insert("request".into(), sent.into());
        map.insert("response".into(), responses(request).into());
        Some(Value::Object(map))
    }
}

fn shared(source: &Object) -> Object {
    let mut map: Object = SHARED
        .iter()
        .filter_map(|key| Some(((*key).to_owned(), present(source, key)?.clone())))
        .collect();
    let events = events(source);
    if !events.is_empty() {
        map.insert("event".into(), events.into());
    }
    if let Some(auth) = auth(source) {
        map.insert("auth".into(), auth);
    }
    map
}

/// `events` là dạng sau của `preRequestScript` và `tests`; có nó thì hai khóa kia chỉ là bản chép.
fn events(source: &Object) -> Vec<Value> {
    if let Some(Value::Array(events)) = present(source, "events") {
        return events.clone();
    }
    [("preRequestScript", "prerequest"), ("tests", "test")]
        .into_iter()
        .filter(|(key, _)| !text(source, key).trim().is_empty())
        .map(|(key, listen)| json!({ "listen": listen, "script": { "exec": text(source, key) } }))
        .collect()
}

fn auth(source: &Object) -> Option<Value> {
    if let Some(auth) = present(source, "auth") {
        return Some(auth.clone());
    }
    let helper = text(source, "currentHelper");
    let kind = match helper.as_str() {
        "" | "normal" | "null" => return None,
        "basicAuth" => "basic",
        "bearerAuth" => "bearer",
        "digestAuth" => "digest",
        "hawkAuth" => "hawk",
        "ntlmAuth" => "ntlm",
        "oAuth1" => "oauth1",
        "oAuth2" => "oauth2",
        "awsSigV4" => "awsv4",
        "noAuth" => "noauth",
        other => other,
    };
    let renamed = |key: &str| match (kind, key) {
        ("hawk", "hawk_id") => "authId".to_owned(),
        ("hawk", "hawk_key") => "authKey".to_owned(),
        ("oauth1", "includeEmptyParams") => "addEmptyParamsToSign".to_owned(),
        _ => key.to_owned(),
    };
    let attributes = present(source, "helperAttributes").and_then(Value::as_object);
    let params: Object = attributes
        .into_iter()
        .flatten()
        .filter(|(key, _)| *key != "id")
        .map(|(key, value)| (renamed(key), value.clone()))
        .collect();
    Some(json!({ "type": kind, (kind): params }))
}

fn sent(source: &Object) -> Object {
    let mut map = Object::new();
    map.insert(
        "method".into(),
        present(source, "method").cloned().unwrap_or("GET".into()),
    );
    map.insert("url".into(), url(source));
    map.insert("header".into(), headers(source));
    if let Some(body) = body(source) {
        map.insert("body".into(), body);
    }
    map
}

/// `queryParams` có cả những dòng đang tắt, thứ không nằm trong chuỗi `url`.
fn url(source: &Object) -> Value {
    let mut url = json!({ "raw": text(source, "url") });
    if let Some(Value::Array(rows)) =
        present(source, "queryParams").filter(|rows| **rows != json!([]))
    {
        url["query"] = switched(rows).into();
    }
    url["variable"] = match present(source, "pathVariableData") {
        Some(Value::Array(rows)) if !rows.is_empty() => switched(rows).into(),
        _ => present(source, "pathVariables")
            .cloned()
            .unwrap_or_default(),
    };
    url
}

/// Đời v1 ghi `enabled`, đời v2 ghi `disabled`.
fn switched(rows: &[Value]) -> Vec<Value> {
    let one = |row: &Value| {
        let mut row = row.as_object()?.clone();
        if row.shift_remove("enabled") == Some(json!(false)) {
            row.insert("disabled".into(), json!(true));
        }
        Some(Value::Object(row))
    };
    rows.iter().filter_map(one).collect()
}

/// Dòng bắt đầu bằng `//` là header đang tắt.
fn headers(source: &Object) -> Value {
    if let Some(Value::Array(rows)) = present(source, "headerData") {
        return switched(rows).into();
    }
    let Some(Value::String(text)) = present(source, "headers") else {
        return present(source, "headers").cloned().unwrap_or_default();
    };
    let row = |line: &str| {
        let line = line.trim();
        let live = line.strip_prefix("//");
        let (key, value) = live.unwrap_or(line).split_once(':')?;
        let mut row = json!({ "key": key.trim(), "value": value.trim() });
        if live.is_some() {
            row["disabled"] = json!(true);
        }
        Some(row)
    };
    text.lines().filter_map(row).collect()
}

fn body(source: &Object) -> Option<Value> {
    let raw = match present(source, "rawModeData") {
        Some(Value::Array(lines)) => {
            let lines: Vec<&str> = lines.iter().filter_map(Value::as_str).collect();
            lines.join("\n")
        }
        Some(Value::String(text)) => text.clone(),
        // Bản cũ nhất ghi thẳng chữ của body vào `data`.
        _ => text(source, "data"),
    };
    let rows = match present(source, "data") {
        Some(Value::Array(rows)) => switched(rows),
        _ => vec![],
    };
    let mut body = match text(source, "dataMode").as_str() {
        "raw" => json!({ "mode": "raw", "raw": raw }),
        "urlencoded" => json!({ "mode": "urlencoded", "urlencoded": rows }),
        "params" => {
            let parts = rows.into_iter().map(|mut row| {
                if row["type"] == "file" {
                    row["src"] = row["value"].take();
                    if let Some(row) = row.as_object_mut() {
                        row.shift_remove("value");
                    }
                }
                row
            });
            json!({ "mode": "formdata", "formdata": parts.collect::<Value>() })
        }
        "binary" => json!({ "mode": "file", "file": { "src": raw } }),
        "graphql" => {
            let data = present(source, "graphqlModeData")
                .cloned()
                .unwrap_or_default();
            json!({ "mode": "graphql", "graphql": data })
        }
        _ => return None,
    };
    if let Some(options) = present(source, "dataOptions") {
        body["options"] = options.clone();
    }
    if source.get("dataDisabled") == Some(&json!(true)) {
        body["disabled"] = json!(true);
    }
    Some(body)
}

fn responses(source: &Object) -> Vec<Value> {
    let list = present(source, "responses").and_then(Value::as_array);
    let list = list.into_iter().flatten().filter_map(Value::as_object);
    let mut responses: Vec<&Object> = list.collect();
    let order = ids(source, "responses_order");
    responses.sort_by_key(|one| {
        order
            .iter()
            .position(|id| *id == id_of(one))
            .unwrap_or(order.len())
    });
    responses.into_iter().map(response).collect()
}

fn response(source: &Object) -> Value {
    let code = |key: &str| {
        source
            .get("responseCode")
            .and_then(|code| code.get(key))
            .cloned()
    };
    let mut map = Object::new();
    let mut put = |key: &str, value: Option<Value>| {
        if let Some(value) = value.filter(|value| !value.is_null()) {
            map.insert(key.into(), value);
        }
    };
    put("id", source.get("id").cloned());
    put("name", source.get("name").cloned());
    put(
        "status",
        code("name").or_else(|| source.get("status").cloned()),
    );
    put("code", code("code"));
    put("_postman_previewlanguage", source.get("language").cloned());
    put("header", source.get("headers").cloned());
    put("cookie", source.get("cookies").cloned());
    put("responseTime", source.get("time").cloned());
    put("body", source.get("text").cloned());
    // Có bản ghi request gốc thành object, có bản ghi thành chuỗi JSON.
    let request = match source.get("request") {
        Some(Value::String(text)) => serde_json::from_str(text).ok(),
        other => other.cloned(),
    };
    put(
        "originalRequest",
        request
            .as_ref()
            .and_then(Value::as_object)
            .map(|one| sent(one).into()),
    );
    Value::Object(map)
}

fn present<'a>(source: &'a Object, key: &str) -> Option<&'a Value> {
    source.get(key).filter(|value| !value.is_null())
}

fn text(source: &Object, key: &str) -> String {
    match source.get(key) {
        Some(Value::String(text)) => text.clone(),
        Some(value @ Value::Number(_)) => value.to_string(),
        _ => String::new(),
    }
}

fn id_of(source: &Object) -> String {
    text(source, "id")
}

fn ids(source: &Object, key: &str) -> Vec<String> {
    let list = source.get(key).and_then(Value::as_array);
    let list = list.into_iter().flatten();
    list.filter_map(Value::as_str).map(str::to_owned).collect()
}
