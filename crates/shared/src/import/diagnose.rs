use s1post_core::APP_NAME;
use s1post_exchange::{Unreadable, xml};

use super::formats;

/// Vì sao không định dạng nào nhận nội dung này, và người dùng nên làm gì.
pub fn unknown(bytes: &[u8]) -> Unreadable {
    let text = String::from_utf8_lossy(bytes);
    let start = text.trim_start_matches('\u{feff}').trim_start();
    if start.is_empty() {
        return Unreadable::new("không có nội dung nào ở đây");
    }
    if start.starts_with(['{', '['])
        && let Err(error) = serde_json::from_str::<serde::de::IgnoredAny>(start)
    {
        let skipped = text[..text.len() - start.len()].matches('\n').count();
        return Unreadable {
            message: "file không phải JSON hợp lệ, có thể nó bị cắt cụt hoặc sửa tay sai".into(),
            at: Some((error.line() + skipped, error.column())),
        };
    }
    let head: String = start.chars().take(200).collect::<String>().to_lowercase();
    if head.starts_with("<!doctype html") || head.starts_with("<html") {
        return Unreadable::new(
            "đây là một trang web chứ không phải file dữ liệu. Hãy lấy địa chỉ tải thẳng của file. Nếu là \
             trang của một repo thì thêm .git vào cuối địa chỉ",
        );
    }
    let is_part = xml::root(bytes).is_some_and(|(space, name)| {
        space.contains("eviware.com/soapui") && name != "soapui-project"
    });
    if is_part {
        return Unreadable::new(
            "đây là một phần của project SoapUI hoặc ReadyAPI lưu dạng thư mục (composite). Hãy chọn \
             cả thư mục của project",
        );
    }
    let mut names: Vec<&str> = vec![];
    for format in formats() {
        if !names.contains(&format.name()) {
            names.push(format.name());
        }
    }
    Unreadable::new(format!(
        "không nhận ra định dạng. {APP_NAME} đọc được: {}",
        names.join(", ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn broken_json_is_pointed_at_even_after_blank_lines() {
        let error = unknown("\n\n{\n  \"a\": 1,,\n}".as_bytes());
        assert_eq!(error.at, Some((4, 10)));
    }

    #[test]
    fn a_part_of_a_split_soapui_project_asks_for_the_folder() {
        let part = br#"<?xml version="1.0"?><con:testCase name="c" xmlns:con="http://eviware.com/soapui/config"/>"#;
        assert!(unknown(part).message.contains("cả thư mục"));
    }

    #[test]
    fn web_pages_and_empty_files_are_named_for_what_they_are() {
        assert!(
            unknown(b" <!DOCTYPE html><html>")
                .message
                .contains("trang web")
        );
        assert!(unknown(b" \n").message.contains("không có nội dung"));
        assert!(unknown("xin chào".as_bytes()).message.contains("Postman"));
    }
}
