mod support;

use std::{path::Path, process::Command};

use serde_json::json;
use support::{Bench, request};

fn git(dir: &Path, args: &[&str]) {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=An Nguyễn",
            "-c",
            "user.email=an@example.com",
        ])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_tells_its_place_and_dates_and_what_git_knows() {
    let bench = Bench::new().await;
    let shop = json!({ "kind": "collection", "name": "Cửa hàng" });
    let shop = bench.add(None, shop).await;
    let doc = request("Tạo đơn", "http://a.test");
    let id = bench.add(Some(&shop), doc).await;

    let facts = bench.call("item.facts", json!({ "id": id })).await;
    assert_eq!(facts["inside"], "collections/cua-hang/tao-don.yaml");
    assert!(facts["path"].as_str().unwrap().ends_with("/tao-don.yaml"));
    assert!(facts["size"].as_u64().unwrap() > 10);
    assert!(facts["modified"].as_i64().unwrap() > 1_700_000_000_000);
    assert_eq!(facts["git"]["state"], "outside");

    let root = bench.root();
    git(&root, &["init", "-q"]);
    let facts = bench.call("item.facts", json!({ "id": id })).await;
    assert_eq!(facts["git"]["state"], "new", "chưa commit lần nào");
    git(&root, &["add", "."]);
    git(&root, &["commit", "-q", "-m", "Thêm | request"]);
    bench
        .call("item.rename", json!({ "id": id, "name": "Đơn mới" }))
        .await;
    git(&root, &["add", "."]);
    git(&root, &["commit", "-q", "-m", "Đổi tên"]);
    let facts = bench.call("item.facts", json!({ "id": id })).await;
    assert_eq!(facts["git"]["commits"], 2);
    assert_eq!(facts["git"]["created"]["title"], "Thêm | request");
    assert_eq!(facts["git"]["changed"]["title"], "Đổi tên");
    assert_eq!(facts["git"]["changed"]["author"], "An Nguyễn");

    std::fs::write(root.join(".git/HEAD"), "hỏng").unwrap();
    let facts = bench.call("item.facts", json!({ "id": id })).await;
    assert_eq!(
        facts["git"]["state"], "unknown",
        "không hỏi được thì nói là không biết"
    );
}
