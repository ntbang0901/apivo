//! Báo cáo HTML gói trong một file, mở được khi không có mạng.

use serde_json::json;

use super::{RunRecord, record};
use crate::masks::Masks;

const PAGE: &str = include_str!("html/page.html");
const STYLE: &str = include_str!("html/style.css");
const SCRIPT: &str = include_str!("html/script.js");

/// Body dài hơn thế này bị cắt, để trình duyệt còn mở nổi file.
const LONGEST_BODY: usize = 200_000;

pub fn write(runs: &[RunRecord], masks: &Masks) -> String {
    let mut items = vec![];
    for (index, run) in runs.iter().enumerate() {
        items.extend(run.results.items.iter().map(|one| {
            let mut item = record::item(one, masks, Some(LONGEST_BODY));
            item["run"] = index.into();
            item
        }));
    }
    let about: Vec<_> = runs.iter().map(|run| record::run(run, masks)).collect();
    let data = json!({"runs": about, "items": items}).to_string();
    PAGE.replace("/*STYLE*/", STYLE)
        .replace("/*SCRIPT*/", SCRIPT)
        // Dữ liệu vào sau cùng, và không được chứa thẻ đóng của chính thẻ script đang giữ nó.
        .replace("/*DATA*/", &data.replace('<', "\\u003c"))
}

#[cfg(test)]
mod tests {
    use s1post_runner::Redactor;
    use serde_json::Value;

    use super::*;
    use crate::sample;

    fn page(run: RunRecord) -> String {
        let masks = Masks::new(Redactor::new());
        masks.learn(&sample::scopes());
        write(&[run], &masks)
    }

    fn data(page: &str) -> Value {
        let (_, rest) = page.split_once("id=\"data\">").unwrap();
        let (data, _) = rest.split_once("</script>").unwrap();
        serde_json::from_str(data).unwrap()
    }

    #[test]
    fn carries_every_result_without_secrets() {
        let page = page(sample::run_record());
        assert!(!page.contains(sample::SECRET));
        let data = data(&page);
        assert_eq!(data["runs"][0]["name"], "Cửa hàng");
        assert_eq!(data["runs"][0]["failures"], 3);
        assert_eq!(data["items"].as_array().unwrap().len(), 4);
        assert_eq!(data["items"][1]["tests"][0]["name"], "trả về <200>");
    }

    #[test]
    fn nothing_from_a_server_can_become_part_of_the_page() {
        let mut run = sample::run_record();
        run.collection.name = "</script><script>alert(1)</script>/*SCRIPT*/".to_owned();
        let page = page(run);
        assert!(!page.contains("<script>alert"));
        assert_eq!(page.matches("</script>").count(), 2);
        assert_eq!(
            data(&page)["runs"][0]["name"],
            "</script><script>alert(1)</script>/*SCRIPT*/"
        );
    }

    #[test]
    fn asks_the_network_for_nothing() {
        let page = page(sample::run_record());
        let frame = page.replace(&data(&page).to_string(), "");
        for source in ["src=", "@import", "url(", "fetch(", "https://"] {
            assert!(!frame.contains(source), "{source}");
        }
        assert!(page.contains("default-src 'none'"));
    }
}
