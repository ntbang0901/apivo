use s1post_store::{Field, HeaderPreset};
use serde_json::Value;

use super::{read_collection, scope::read_scope};
use crate::{
    Beside, Bundle, Chosen, Format, Source, Unreadable, looks_secret,
    text::{decode, top_keys},
};

/// Toàn bộ dữ liệu của một tài khoản trong một file JSON. Bản ZIP chứa từng collection và môi trường
/// thành file riêng, nên các định dạng kia đọc được luôn.
pub struct DataDump;

impl Format for DataDump {
    fn id(&self) -> &'static str {
        "postman-dump"
    }

    fn name(&self) -> &'static str {
        "Postman data dump"
    }

    fn recognizes(&self, source: &Source) -> bool {
        let text = decode(source.bytes);
        let keys = top_keys(&text);
        let has = |key: &str| keys.contains(&key);
        has("collections") && (has("environments") || has("globals") || has("headerPresets"))
    }

    fn read(&self, source: &Source, _: &Chosen, beside: &dyn Beside) -> Result<Bundle, Unreadable> {
        let dump = super::json(source.bytes)?;
        let list = |key: &str| {
            dump.get(key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
        };
        let name = |value: &Value| {
            let info = value.get("info").unwrap_or(value);
            info.get("name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        let mut bundle = Bundle::default();
        // Môi trường đứng trước, để bí mật tìm thấy trong collection không mang tên trùng với biến của nó.
        for environment in list("environments") {
            if let Err(error) = read_scope(environment, false, &mut bundle) {
                bundle.note(
                    name(environment),
                    format!("môi trường này bị bỏ qua: {error}"),
                );
            }
        }
        for collection in list("collections") {
            if let Err(error) = read_collection(collection, beside, &mut bundle) {
                bundle.note(
                    name(collection),
                    format!("collection này bị bỏ qua: {error}"),
                );
            }
        }
        if let Some(globals) = dump.get("globals").filter(|value| !value.is_null())
            && let Err(error) = read_scope(globals, true, &mut bundle)
        {
            bundle.note("", format!("biến toàn cục bị bỏ qua: {error}"));
        }
        for preset in list("headerPresets") {
            read_preset(name(preset), preset, &mut bundle);
        }
        Ok(bundle)
    }
}

fn read_preset(name: String, preset: &Value, bundle: &mut Bundle) {
    let text = |row: &Value, key: &str| {
        let value = row.get(key).and_then(Value::as_str);
        value.unwrap_or_default().to_owned()
    };
    let rows = preset.get("headers").and_then(Value::as_array);
    let headers: Vec<Field> = rows
        .into_iter()
        .flatten()
        .map(|row| Field {
            name: text(row, "key"),
            value: Some(text(row, "value")),
            description: text(row, "description"),
            enabled: row.get("enabled").and_then(Value::as_bool) != Some(false),
        })
        .filter(|field| !field.name.trim().is_empty())
        .collect();
    if headers.is_empty() {
        bundle.note(name, "mẫu header này trống nên không được nhập");
        return;
    }
    let is_written = |field: &Field| {
        let value = field.value.as_deref().unwrap_or_default();
        let sensitive = field.name.eq_ignore_ascii_case("authorization")
            || field.name.eq_ignore_ascii_case("cookie")
            || looks_secret(&field.name, value);
        sensitive && !value.trim().is_empty() && !value.contains("{{")
    };
    if headers.iter().any(is_written) {
        bundle.note(
            name.clone(),
            "mẫu header này ghi thẳng mật khẩu hoặc token, nên nó sẽ nằm trong file của workspace. \
             Hãy đổi thành biến bí mật nếu workspace được đưa lên Git",
        );
    }
    bundle.header_presets.push(HeaderPreset {
        id: preset
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        name,
        headers,
    });
}
