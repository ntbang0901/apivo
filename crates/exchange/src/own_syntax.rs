use s1post_dynamic::expression::is_extended;
use s1post_model::variable_names;
use serde_json::Value;

/// Những đoạn `{{…}}` chỉ app này hiểu, như `{{khóa | sha256}}` hay `{{?Mã OTP}}`, mỗi đoạn một lần. Dành
/// cho nơi xuất sang app khác: ở đó chúng sẽ được gửi đi nguyên chữ.
pub fn own_syntax(doc: &Value) -> Vec<String> {
    let mut found = vec![];
    gather(doc, &mut found);
    found
}

fn gather(value: &Value, found: &mut Vec<String>) {
    match value {
        Value::String(text) => {
            for name in variable_names(text).filter(|name| is_extended(name)) {
                if !found.iter().any(|old| old == name) {
                    found.push(name.to_owned());
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|item| gather(item, found)),
        Value::Object(map) => map.values().for_each(|value| gather(value, found)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn finds_only_what_other_apps_cannot_read() {
        let doc = json!({
            "url": "{{base}}/{{$guid}}/{{?Mã}}",
            "headers": [{ "value": "{{khóa | sha256}} {{a|b}}" }, { "value": "{{?Mã}}" }],
            "body": { "text": "{{$file('./a.txt')}}" },
        });
        assert_eq!(
            own_syntax(&doc),
            ["?Mã", "khóa | sha256", "$file('./a.txt')"]
        );
    }
}
