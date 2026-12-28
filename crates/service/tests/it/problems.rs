use std::fs;

use serde_json::{Value, json};

use crate::support::{Bench, request};

async fn problems(bench: &Bench) -> Vec<(String, String)> {
    let found = bench.call("problem.list", json!({})).await;
    found
        .as_array()
        .unwrap()
        .iter()
        .map(|one| {
            (
                one["code"].as_str().unwrap().to_owned(),
                one["path"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

async fn path_of(bench: &Bench, id: &str) -> String {
    let found = bench.call("file.locate", json!({ "id": id })).await;
    found["path"].as_str().unwrap().to_owned()
}

async fn one_request(bench: &Bench) -> (String, String) {
    let collection = bench
        .add(None, json!({ "kind": "collection", "name": "Cửa hàng" }))
        .await;
    let item = bench
        .add(Some(&collection), request("Tạo đơn", "https://a.test"))
        .await;
    let path = path_of(bench, &item).await;
    (item, path)
}

#[tokio::test]
async fn a_broken_file_is_listed_edited_raw_and_becomes_usable_again() {
    let bench = Bench::new().await;
    let (item, path) = one_request(&bench).await;
    let full = bench.root().join(&path);
    let good = fs::read_to_string(&full).unwrap();
    fs::write(&full, good.replace("https://a.test", "{{host}}")).unwrap();
    bench.call("workspace.reload", json!({})).await;
    assert_eq!(
        problems(&bench).await,
        [("broken".to_owned(), path.clone())]
    );

    let read = bench.call("file.read", json!({ "path": path })).await;
    let still: Value = bench
        .call("file.check", json!({ "path": path, "text": read["text"] }))
        .await;
    assert_eq!(still[0]["code"], "broken");
    assert!(still[0]["line"].is_number(), "{still}");
    let clean = bench
        .call("file.check", json!({ "path": path, "text": good }))
        .await;
    assert_eq!(clean, json!([]));

    bench
        .call(
            "file.save",
            json!({ "path": path, "text": good, "revision": read["revision"] }),
        )
        .await;
    assert_eq!(problems(&bench).await, []);
    let again = bench.call("item.read", json!({ "id": item })).await;
    assert_eq!(again["doc"]["url"], "https://a.test");

    // A version read before saving can no longer overwrite.
    let stale = bench
        .fails(
            "file.save",
            json!({ "path": path, "text": "x", "revision": read["revision"] }),
        )
        .await;
    assert_eq!(stale.code, s1post_service::ErrorCode::Conflict);
    assert_eq!(fs::read_to_string(&full).unwrap(), good);
}

#[tokio::test(flavor = "multi_thread")]
async fn of_two_windows_saving_the_same_file_only_one_wins() {
    let bench = Bench::new().await;
    fs::write(bench.root().join("ghi-chu.txt"), "cũ").unwrap();
    for _ in 0..20 {
        let read = bench
            .call("file.read", json!({ "path": "ghi-chu.txt" }))
            .await;
        let texts = ["một", "hai", "ba"].map(|text| format!("{text} {}", read["revision"]));
        let saves = texts.clone().map(|text| {
            let params =
                json!({ "path": "ghi-chu.txt", "text": text, "revision": read["revision"] });
            let (app, workspace) = (bench.app.clone(), bench.workspace.clone());
            tokio::spawn(async move { app.call(Some(&workspace), "file.save", params).await })
        });
        let mut kept = vec![];
        for (save, text) in saves.into_iter().zip(texts) {
            if save.await.unwrap().is_ok() {
                kept.push(text);
            }
        }
        let now = fs::read_to_string(bench.root().join("ghi-chu.txt")).unwrap();
        assert_eq!(kept, [now]);
    }
}

#[tokio::test]
async fn new_files_are_made_only_where_they_belong() {
    let bench = Bench::new().await;
    let root = bench.root();
    let make = |path: &str| json!({ "path": path });
    let made = bench
        .call("file.create", make("dữ liệu/ khách 😀.csv"))
        .await;
    assert_eq!(made, make("dữ liệu/khách 😀.csv"));
    assert_eq!(
        fs::read_to_string(root.join("dữ liệu/khách 😀.csv")).unwrap(),
        ""
    );
    fs::write(root.join("ghi-chu.txt"), "giữ").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(root.parent().unwrap(), root.join("ra-ngoai")).unwrap();
    for path in [
        "",
        "/etc/x",
        "../ngoai.txt",
        "a//b.txt",
        "con.txt",
        ".env.local",
        ".git/hooks/x",
        "s1post.yaml",
        "globals.yaml",
        "environments/a.yaml",
        "collections/a/b.yaml",
        "ghi-chu.txt",
        "ra-ngoai/moi/x.txt",
    ] {
        bench.fails("file.create", make(path)).await;
    }
    assert_eq!(fs::read_to_string(root.join("ghi-chu.txt")).unwrap(), "giữ");
    assert!(!root.parent().unwrap().join("moi").exists());
}

#[tokio::test]
async fn one_click_fixes_only_what_the_check_offers() {
    let bench = Bench::new().await;
    let (item, path) = one_request(&bench).await;
    let copy = path.replace(".yaml", "-chep.yaml");
    fs::copy(bench.root().join(&path), bench.root().join(&copy)).unwrap();
    bench.call("workspace.reload", json!({})).await;
    let found = bench.call("problem.list", json!({})).await;
    assert_eq!(found[0]["code"], "duplicateId", "{found}");
    let which = found[0]["path"].clone();
    bench
        .call(
            "problem.fix",
            json!({ "path": which, "fix": found[0]["fix"] }),
        )
        .await;
    assert_eq!(problems(&bench).await, []);
    bench.call("item.read", json!({ "id": item })).await;

    let refused = bench
        .fails(
            "problem.fix",
            json!({ "path": "../ngoai.yaml", "fix": { "type": "newId" } }),
        )
        .await;
    assert!(refused.message.contains("no longer"), "{refused}");
}

#[tokio::test]
async fn the_editor_stays_inside_the_workspace_and_keeps_secrets_out() {
    let bench = Bench::new().await;
    let root = bench.root();
    fs::write(root.join("du-lieu.csv"), "a,b\r\n1,2\r\n").unwrap();
    fs::write(root.join(".env"), "KHOA=bi-mat\n").unwrap();
    fs::write(root.join(".gitignore"), "x\n").unwrap();
    let outside = root.parent().unwrap().join("ngoai.txt");
    fs::write(&outside, "ngoài").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&outside, root.join("lien-ket.txt")).unwrap();

    let others = bench.call("file.list", json!({})).await;
    assert_eq!(others, json!([".gitignore", "du-lieu.csv"]));
    for path in ["../ngoai.txt", ".env", ".git/config", "lien-ket.txt"] {
        bench.fails("file.read", json!({ "path": path })).await;
    }

    // A Windows-style file keeps its line endings.
    let read = bench
        .call("file.read", json!({ "path": "du-lieu.csv" }))
        .await;
    bench
        .call(
            "file.save",
            json!({ "path": "du-lieu.csv", "text": "a,b\n3,4\n", "revision": read["revision"] }),
        )
        .await;
    assert_eq!(
        fs::read(root.join("du-lieu.csv")).unwrap(),
        b"a,b\r\n3,4\r\n"
    );

    // Secret variable values cannot be saved to the file.
    let secret = json!({ "kind": "environment", "name": "Thật", "variables": [{ "name": "pw", "secret": true }] });
    let environment = bench.add(None, secret).await;
    let path = path_of(&bench, &environment).await;
    let read = bench.call("file.read", json!({ "path": path })).await;
    let written = read["text"]
        .as_str()
        .unwrap()
        .replace("secret: true", "secret: true\n  value: lo-khoa");
    let refused = bench
        .fails(
            "file.save",
            json!({ "path": path, "text": written, "revision": read["revision"] }),
        )
        .await;
    assert!(
        refused.message.contains("pw") && !refused.message.contains("lo-khoa"),
        "{refused}"
    );
    assert_eq!(fs::read_to_string(root.join(&path)).unwrap(), read["text"]);
}
