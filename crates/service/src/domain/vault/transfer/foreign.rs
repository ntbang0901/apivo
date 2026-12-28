//! File két của app khác, chưa mã hóa.
//!
//! Không có tài liệu nào nói đúng tên từng ô, nên nhận mọi tên hợp lý: một danh sách, hoặc một object có
//! danh sách bên trong, mỗi dòng có tên và giá trị.

use serde_json::{Map, Value};

use super::Carried;
use crate::ApiError;

const LISTS: [&str; 6] = [
    "secrets",
    "items",
    "values",
    "vault",
    "vaultSecrets",
    "data",
];
const NAMES: [&str; 3] = ["key", "name", "secretKey"];
const DOMAINS: [&str; 5] = [
    "domains",
    "allowedDomains",
    "allowed_domains",
    "domain",
    "allowedDomain",
];

pub(super) fn read(whole: &Value) -> Result<Vec<Carried>, ApiError> {
    let rows = rows(whole).ok_or_else(|| {
        ApiError::refused(
                        "no list of secrets was found in this file. If another app encrypted it, export it again \
                          without encryption, then import"
        )
    })?;
    let items: Vec<Carried> = rows.iter().filter_map(item).collect();
    if items.is_empty() {
        return Err(ApiError::refused("this file has no secrets to import"));
    }
    Ok(items)
}

fn rows(whole: &Value) -> Option<Vec<Map<String, Value>>> {
    let list = match whole {
        Value::Array(list) => list,
        Value::Object(fields) => {
            let named = LISTS.iter().find_map(|name| fields.get(*name));
            return rows(named?);
        }
        _ => return None,
    };
    Some(
        list.iter()
            .filter_map(|row| row.as_object().cloned())
            .collect(),
    )
}

fn item(row: &Map<String, Value>) -> Option<Carried> {
    let name = NAMES.iter().find_map(|name| row.get(*name)?.as_str())?;
    let domains = DOMAINS.iter().find_map(|name| row.get(*name));
    let is_on = |name: &str| row.get(name).and_then(Value::as_bool);
    Some(Carried {
        name: name.to_owned(),
        value: match row.get("value") {
            None | Some(Value::Null) => None,
            Some(Value::String(text)) => Some(text.clone()),
            Some(other) => Some(other.to_string()),
        },
        note: ["description", "note"]
            .iter()
            .find_map(|name| row.get(*name)?.as_str())
            .unwrap_or_default()
            .to_owned(),
        domains: match domains {
            Some(Value::String(text)) => text.split([',', ' ', '\n']).map(str::to_owned).collect(),
            Some(Value::Array(list)) => list.iter().map(domain).collect(),
            None | Some(Value::Null) => vec![],
            Some(other) => vec![domain(other)],
        },
        enabled: is_on("enabled").unwrap_or(!is_on("disabled").unwrap_or(false)),
    })
}

/// Dòng không đọc được phải thành một dòng sai chứ không được mất đi, vì danh sách trống là gửi đi đâu
/// cũng được.
fn domain(value: &Value) -> String {
    let text = value.as_str().or_else(|| {
        ["domain", "host", "value"]
            .iter()
            .find_map(|name| value[*name].as_str())
    });
    text.map_or_else(|| value.to_string(), str::to_owned)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn read_all(whole: Value) -> Vec<(String, Option<String>, Vec<String>, bool)> {
        let items = read(&whole).ok().unwrap_or_default().into_iter();
        items
            .map(|item| (item.name, item.value, item.domains, item.enabled))
            .collect()
    }

    #[test]
    fn common_shapes_are_understood() {
        let expected = [(
            "khóa".to_owned(),
            Some("v1".to_owned()),
            vec!["a.test".to_owned(), "b.test".to_owned()],
            true,
        )];
        for whole in [
            json!([{ "key": "khóa", "value": "v1", "domains": ["a.test", "b.test"] }]),
            json!({ "secrets": [{ "name": "khóa", "value": "v1", "allowedDomains": "a.test,b.test", "enabled": true }] }),
            json!({ "data": { "values": [{ "key": "khóa", "value": "v1", "domains": [{ "domain": "a.test" }, "b.test"] }] } }),
        ] {
            assert_eq!(read_all(whole.clone()), expected, "{whole}");
        }
        assert_eq!(
            read_all(json!([{ "key": "số", "value": 7, "disabled": true }, "rác", { "value": 1 }])),
            [("số".to_owned(), Some("7".to_owned()), vec![], false)]
        );
    }

    #[test]
    fn an_unreadable_host_list_does_not_become_an_empty_one() {
        for domains in [json!({ "a.test": true }), json!([{ "x": 1 }]), json!(false)] {
            let items = read_all(json!([{ "key": "k", "value": "v", "domains": domains }]));
            assert!(!items[0].2.is_empty(), "{domains}");
        }
        assert!(
            read_all(json!([{ "key": "k", "domains": null }]))[0]
                .2
                .is_empty()
        );
    }

    #[test]
    fn a_file_without_secrets_is_refused() {
        for whole in [
            json!({ "ciphertext": "x" }),
            json!([]),
            json!("x"),
            json!(null),
        ] {
            assert!(read(&whole).is_err(), "{whole}");
        }
    }
}
