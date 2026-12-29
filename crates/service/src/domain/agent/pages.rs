//! Long answers, whole parts at a time or cut.

use apivo_agent::tools::PAGE;
use serde_json::json;

/// Tools that take `offset`.
pub(super) const HAS_OFFSET: [&str; 2] = ["read", "read_result"];

/// A long answer in parts that join into the whole. Secrets are covered before, so none is split
/// over two parts.
pub(super) fn part(text: String, offset: Option<u64>) -> String {
    let from = offset.unwrap_or(0) as usize;
    if from == 0 && text.chars().count() <= PAGE {
        return text;
    }
    // A quote inside a string takes two characters.
    let mut size = 0;
    let cut: String = text
        .chars()
        .skip(from)
        .take_while(|one| {
            size += 1 + usize::from(matches!(one, '"' | '\\'));
            size < PAGE - 200
        })
        .collect();
    let next = from + cut.chars().count();
    let mut told = json!({ "part": cut, "offset": from });
    if text.chars().nth(next).is_some() {
        told["nextOffset"] = json!(next);
        told["note"] = json!("Call again with nextOffset and join the parts.");
    }
    told.to_string()
}

/// Cuts a long answer, saying so.
pub(super) fn page(text: String) -> String {
    match text.char_indices().nth(PAGE) {
        Some((end, _)) => format!(
            "{}\n... cut at {PAGE} characters. Ask for less at once.",
            &text[..end]
        ),
        None => text,
    }
}
