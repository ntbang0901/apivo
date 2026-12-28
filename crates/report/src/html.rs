//! HTML report packed into a single file that opens without a network.

use s1post_core::APP_NAME;
use serde_json::{Value, json};

const PAGE: &str = include_str!("html/page.html");
const STYLE: &str = include_str!("html/style.css");
const SCRIPT: &str = include_str!("html/script.js");

/// `runs` holds one summary per collection, `items` one entry per request, with `run` as the index
/// into `runs`. Secrets must already be masked.
pub fn page(runs: &[Value], items: &[Value]) -> String {
    let data = json!({"runs": runs, "items": items}).to_string();
    PAGE.replace("/*STYLE*/", STYLE)
        .replace("/*SCRIPT*/", SCRIPT)
        .replace("%APP_NAME%", APP_NAME)
        // Data goes in last, and must not contain the closing tag of the script element that holds it.
        .replace("/*DATA*/", &data.replace('<', "\\u003c"))
}
