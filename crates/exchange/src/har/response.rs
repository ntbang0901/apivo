use base64::{Engine, engine::general_purpose::STANDARD};
use s1post_store::{ExampleDoc, ExampleResponse, Field, new_id};
use serde_json::Value;

use crate::foreign::{field_of, list_of};

/// A larger body makes the request file heavy, while an example only needs to show the shape of the response.
const LIMIT: usize = 1024 * 1024;

/// `None` when the call has no response, for instance when canceled midway.
pub(super) fn example(response: &Value) -> Option<ExampleDoc> {
    let status = response.get("status")?.as_u64()?;
    let status = u16::try_from(status).ok().filter(|status| *status > 0)?;
    let reason = field_of(response, "statusText");
    let content = &response["content"];
    let mut body = field_of(content, "text");
    let mut base64 = field_of(content, "encoding") == "base64";
    if base64
        && let Ok(bytes) = STANDARD.decode(body.trim())
        && let Ok(text) = String::from_utf8(bytes)
        && !text.contains('\0')
    {
        body = text;
        base64 = false;
    }
    let cut = body.len() > LIMIT;
    if cut {
        let mut end = LIMIT;
        while !body.is_char_boundary(end) {
            end -= 1;
        }
        // Base64 cut in the middle of a group of four can no longer be decoded.
        if base64 {
            end -= end % 4;
        }
        body.truncate(end);
    }
    let headers = list_of(response, "headers")
        .iter()
        .map(|header| Field::new(field_of(header, "name"), field_of(header, "value")))
        .filter(|header| !header.name.is_empty() && !header.name.starts_with(':'))
        .collect();
    let name = format!("{status} {reason}").trim().to_owned();
    Some(ExampleDoc {
        id: new_id(),
        name,
        response: ExampleResponse {
            status,
            reason,
            headers,
            body,
            base64,
            cut,
            ..ExampleResponse::default()
        },
        ..ExampleDoc::default()
    })
}
