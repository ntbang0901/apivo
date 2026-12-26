//! Nhật ký của app: có đủ để tìm ra chỗ hỏng, mà không có chữ nào của người dùng.

mod support;

use std::fs;

use serde_json::json;
use support::Bench;

impl Bench {
    async fn log_file(&self) -> std::path::PathBuf {
        let info = self.call("app.info", json!({})).await;
        info["logFile"].as_str().unwrap().into()
    }

    async fn log(&self) -> String {
        fs::read_to_string(self.log_file().await).unwrap()
    }
}

#[tokio::test]
async fn each_start_leaves_a_line_with_the_version() {
    let bench = Bench::new().await.restart().await;
    let file = bench.log_file().await;
    assert!(file.starts_with(bench.data_dir()), "{}", file.display());
    let log = bench.log().await;
    let started = format!("mở app {}", env!("CARGO_PKG_VERSION"));
    assert_eq!(log.matches(&started).count(), 2, "{log}");
    let year = log.split('-').next().unwrap();
    assert!(year.parse::<u32>().is_ok_and(|year| year >= 2026), "{log}");
}

#[tokio::test]
async fn a_failure_inside_the_app_is_logged_with_the_call_that_failed() {
    let bench = Bench::new().await;
    let db = rusqlite::Connection::open(bench.data_dir().join("s1post.db")).unwrap();
    db.execute_batch("DROP TABLE state").unwrap();
    let error = bench.fails("state.all", json!({})).await;
    let log = bench.log().await;
    let line = log.lines().last().unwrap();
    assert!(line.contains("state.all"), "{log}");
    assert!(line.contains(&error.message), "{log}");
}

/// Lỗi do người dùng làm sai thì họ đã thấy lời báo, và nó hay kèm tên thứ họ đang làm.
#[tokio::test]
async fn an_ordinary_refusal_is_not_logged() {
    let bench = Bench::new().await;
    let before = bench.log().await;
    bench.fails("item.read", json!({ "id": "khong-co" })).await;
    bench.fails("khong.co", json!({})).await;
    assert_eq!(bench.log().await, before);
}

#[tokio::test]
async fn a_broken_screen_is_logged_without_what_people_typed() {
    let bench = Bench::new().await;
    let stack = "SyntaxError: \"sk_live_1\" is not valid JSON\n\
                 draw@tauri://localhost/assets/index.js:12:345\n\
                 @tauri://localhost/assets/index.js:9:1";
    let params = json!({
        "place": "tab:item",
        "name": "SyntaxError",
        "message": "Unexpected token 's', \"sk_live_1\" is not valid JSON",
        "stack": stack,
    });
    bench.call("app.report", params).await;
    let log = bench.log().await;
    let entry = log.split_once("tab:item").unwrap().1;
    assert!(entry.contains("SyntaxError"), "{log}");
    assert!(entry.contains("is not valid JSON"), "{log}");
    assert!(
        entry.contains("\n    draw@tauri://localhost/assets/index.js:12:345"),
        "{log}"
    );
    assert!(!log.contains("sk_live"), "{log}");
}
