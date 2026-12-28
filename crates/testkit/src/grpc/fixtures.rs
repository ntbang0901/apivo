//! Prebuilt bytes for the Node gRPC server of the UI tests, since Node has no protobuf.

use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};

use super::{orders, reflection, shop_schema};

pub fn e2e_fixtures() -> Value {
    let (services, files) = reflection::everything(&shop_schema());
    let refusal = orders::refusal_with_details();
    let refusal: serde_json::Map<String, Value> = refusal
        .iter()
        .map(|(name, value)| {
            let value = value.to_str().expect("trailers are ASCII");
            (name.as_str().to_owned(), Value::from(value))
        })
        .collect();
    json!({
        "services": STANDARD.encode(services),
        "files": STANDARD.encode(files),
        "refusal": refusal,
    })
}
