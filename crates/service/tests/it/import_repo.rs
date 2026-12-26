//! Nhập từ một repo Git: chọn nhánh và thư mục. Repo ở đây là một thư mục trần trên máy.

use std::fs;

use serde_json::{Value, json};

use crate::{git::git, support::Bench};

/// Repo có nhánh `main` trống và nhánh `tinh-nang/moi` chứa một lệnh cURL trong thư mục `api`.
fn shared(bench: &Bench) -> String {
    let dir = bench.dir().join("chung");
    let config = bench.dir().join("gitconfig");
    fs::write(&config, "[user]\nname = a\nemail = a@a.test\n").unwrap();
    fs::create_dir(&dir).unwrap();
    let run = |args: &[&str]| git(&dir, &config, args);
    run(&["init", "--quiet", "--initial-branch=main"]);
    run(&["commit", "--quiet", "--allow-empty", "-m", "một"]);
    run(&["switch", "--quiet", "--create", "tinh-nang/moi"]);
    fs::create_dir(dir.join("api")).unwrap();
    fs::write(dir.join("api/đơn hàng.sh"), "curl https://a.test/don").unwrap();
    fs::write(dir.join("khác.sh"), "curl https://a.test/khac").unwrap();
    run(&["add", "."]);
    run(&["commit", "--quiet", "-m", "hai"]);
    run(&["switch", "--quiet", "main"]);
    format!("file://{}", dir.display())
}

async fn address(bench: &Bench, text: &str) -> Value {
    bench.call("import.address", json!({ "text": text })).await
}

#[tokio::test]
async fn a_branch_and_a_folder_can_be_chosen_before_reading_a_repository() {
    let bench = Bench::new().await;
    let url = shared(&bench);
    assert_eq!(
        address(&bench, &url).await,
        json!({ "branch": "", "folder": "" })
    );
    assert_eq!(
        address(&bench, "https://github.com/a/b/tree/dev/x").await,
        json!({ "branch": "dev", "folder": "x" })
    );
    assert_eq!(address(&bench, "curl https://a.test").await, Value::Null);

    let found = bench.call("import.branches", json!({ "text": url })).await;
    assert_eq!(found["default"], "main");
    assert_eq!(found["branches"], json!(["main", "tinh-nang/moi"]));

    let source =
        json!({ "type": "text", "text": url, "branch": "tinh-nang/moi", "folder": "/api/" });
    let plan = bench
        .call("import.read", json!({ "id": "lần", "sources": [source] }))
        .await;
    let files = plan["files"].as_array().unwrap();
    assert_eq!(files.len(), 1, "{plan}");
    assert!(
        files[0]["name"].as_str().unwrap().ends_with("đơn hàng.sh"),
        "{plan}"
    );

    for (branch, folder, told) in [
        ("không-có", "", "không có nhánh này"),
        ("tinh-nang/moi", "../x", "không hợp lệ"),
        ("tinh-nang/moi", "không-có", "không có thư mục"),
    ] {
        let source = json!({ "type": "text", "text": url, "branch": branch, "folder": folder });
        let params = json!({ "id": "hỏng", "sources": [source] });
        let plan = bench.call("import.read", params).await;
        assert!(plan.to_string().contains(told), "{branch} {folder}: {plan}");
    }
}
