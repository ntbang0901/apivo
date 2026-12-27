use s1post_core::APP_NAME;
use serde_json::Value;

use super::{read_collection, scope::read_scope};
use crate::{
    Beside, Bundle, Chosen, Format, Source, Unreadable,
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
            bundle.note(
                name(preset),
                format!(
                    "bộ header mẫu chưa có chỗ chứa trong {APP_NAME} nên không được nhập. Hãy đặt \
                     các header dùng chung ở collection hoặc folder"
                ),
            );
        }
        Ok(bundle)
    }
}
