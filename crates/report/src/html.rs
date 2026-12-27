//! Báo cáo HTML gói trong một file, mở được khi không có mạng.

use s1post_core::APP_NAME;
use serde_json::{Value, json};

const PAGE: &str = include_str!("html/page.html");
const STYLE: &str = include_str!("html/style.css");
const SCRIPT: &str = include_str!("html/script.js");

/// `runs` là tổng kết của từng collection, `items` là từng request, với `run` là vị trí trong
/// `runs`. Bí mật phải được che từ trước.
pub fn page(runs: &[Value], items: &[Value]) -> String {
    let data = json!({"runs": runs, "items": items}).to_string();
    PAGE.replace("/*STYLE*/", STYLE)
        .replace("/*SCRIPT*/", SCRIPT)
        .replace("%APP_NAME%", APP_NAME)
        // Dữ liệu vào sau cùng, và không được chứa thẻ đóng của chính thẻ script đang giữ nó.
        .replace("/*DATA*/", &data.replace('<', "\\u003c"))
}
