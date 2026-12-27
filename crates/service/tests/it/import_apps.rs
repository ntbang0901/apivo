//! Chuyển dữ liệu từ app khác: tìm chỗ app đó cất trên máy, và không để giá trị bí mật vào file.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use crate::support::Bench;

fn fixture(name: &str) -> PathBuf {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../exchange/tests/fixtures");
    fixtures.join(name)
}

fn copy(from: &Path, to: &Path) {
    if from.is_dir() {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap() {
            let name = entry.unwrap().file_name();
            copy(&from.join(&name), &to.join(&name));
        }
    } else {
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::copy(from, to).unwrap();
    }
}

async fn find(bench: &Bench, app: &str, look: bool) -> Value {
    bench
        .call("import.find", json!({ "app": app, "look": look }))
        .await
}

/// Thư mục thật trong HOME giả ứng với một đường dẫn viết gọn.
fn in_home(bench: &Bench, shown: &Value) -> PathBuf {
    let rest = shown.as_str().unwrap().strip_prefix("~/").unwrap();
    bench.dir().join("nha").join(rest)
}

async fn read(bench: &Bench, paths: &[PathBuf]) -> Value {
    let sources: Vec<_> = paths
        .iter()
        .map(|path| json!({ "type": "path", "path": path }))
        .collect();
    let params = json!({ "id": "lần", "sources": sources });
    bench.call("import.read", params).await
}

/// Lấy mọi collection và môi trường trong bản kế hoạch.
async fn take_all(bench: &Bench, plan: &Value) -> Value {
    let choice = |file: &Value| {
        let add = |list: &str| vec!["add"; file[list].as_array().unwrap().len()];
        json!({
            "file": file["id"],
            "collections": add("collections"),
            "environments": add("environments"),
        })
    };
    let choices: Vec<_> = plan["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(choice)
        .collect();
    let params = json!({ "id": "lần", "choices": choices });
    bench.call("import.apply", params).await
}

#[tokio::test(flavor = "multi_thread")]
async fn what_other_apps_left_on_this_machine_is_found_and_imported() {
    let bench = Bench::new().await;
    let looked = find(&bench, "insomnia", false).await;
    assert_eq!(looked["places"], json!([]));
    assert!(looked["searched"][0].as_str().unwrap().starts_with("~/"));
    assert_eq!(find(&bench, "insomnia", true).await["places"], json!([]));

    let insomnia = in_home(&bench, &looked["searched"][0]);
    copy(&fixture("insomnia/data"), &insomnia);
    let thunder = find(&bench, "thunderClient", false).await;
    let thunder = in_home(&bench, &thunder["searched"][0]);
    copy(&fixture("thunder/thunder-tests"), &thunder);
    let bruno = find(&bench, "bruno", false).await;
    let bruno = in_home(&bench, &bruno["searched"][0]);
    let kept = bench.dir().join("nha/dự án/mở");
    copy(&fixture("bruno/open"), &kept);
    fs::create_dir_all(&bruno).unwrap();
    let preferences = json!({ "lastOpenedCollections": [kept] });
    fs::write(bruno.join("preferences.json"), preferences.to_string()).unwrap();

    let mut formats = vec![];
    for (app, requests) in [("insomnia", 1), ("thunderClient", 2), ("bruno", 1)] {
        let found = find(&bench, app, true).await;
        assert_eq!(
            found["places"].as_array().unwrap().len(),
            1,
            "{app}: {found}"
        );
        let place = &found["places"][0];
        assert_eq!(place["requests"], requests, "{app}");
        assert!(place["shown"].as_str().unwrap().starts_with("~/"));
        let plan = read(&bench, &[place["path"].as_str().unwrap().into()]).await;
        formats.push(plan["files"][0]["format"].clone());
        take_all(&bench, &plan).await;
    }
    assert_eq!(formats, ["insomnia", "thunder-client", "bruno"]);
    let tree = bench.call("workspace.tree", json!({})).await;
    let names = tree["nodes"].to_string();
    for name in ["Trên máy", "Tên mới", "Trong repo"] {
        assert!(names.contains(name), "thiếu {name}: {names}");
    }
    // Không app nào bị ghi thêm vào thư mục của nó.
    assert_eq!(fs::read_dir(&thunder).unwrap().count(), 3);
    assert_eq!(fs::read_dir(&insomnia).unwrap().count(), 4);
}

#[tokio::test(flavor = "multi_thread")]
async fn values_in_the_env_file_of_a_collection_folder_come_with_it() {
    let bench = Bench::new().await;
    for (folder, name, value) in [
        ("bruno/shop", "API_SECRET", "bi-mat-trong-dot-env-41"),
        ("http", "API_USER", "lan"),
    ] {
        let plan = read(&bench, &[fixture(folder)]).await;
        let done = take_all(&bench, &plan).await;
        let items = done["items"].as_array().unwrap();
        let collection = items.iter().find(|item| item["kind"] == "collection");
        let params = json!({ "scope": collection.unwrap()["id"], "name": name });
        assert_eq!(
            bench.call("variables.reveal", params).await,
            value,
            "{folder}: {done}"
        );
    }
    assert!(!bench.files().contains("bi-mat-trong-dot-env-41"));
}

/// File `.env` mà biến nào cũng đã vào collection thì không cần thành thêm một môi trường.
#[tokio::test(flavor = "multi_thread")]
async fn an_env_file_is_marked_only_when_the_collection_already_holds_all_of_it() {
    let bench = Bench::new().await;
    let request = "@a = {{$dotenv API_A}}\n\nGET http://a.test/{{a}}\n";
    for (folder, env, covered) in [
        ("đủ", "API_A=một\n", json!("api")),
        ("thừa", "API_A=một\nDB_URL=hai\n", Value::Null),
    ] {
        let dir = bench.dir().join(folder);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("api.http"), request).unwrap();
        fs::write(dir.join(".env"), env).unwrap();
        let plan = read(&bench, &[dir]).await;
        let files = plan["files"].as_array().unwrap();
        let dotenv = files
            .iter()
            .find(|file| file["format"] == "dotenv")
            .unwrap();
        assert_eq!(dotenv["coveredBy"], covered, "{folder}: {plan}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn no_secret_of_an_imported_file_reaches_a_workspace_file() {
    let bench = Bench::new().await;
    let files = [
        "har/shop.har",
        "insomnia/export-v4.json",
        "insomnia/export-v5.yaml",
        "bruno/export.json",
        "bruno/open",
        "hoppscotch/collection.json",
        "hoppscotch/environments.json",
        "thunder/thunder-collection_shop.json",
        "thunder/thunder-environment_staging.json",
        "http",
    ];
    for name in files {
        let plan = read(&bench, &[fixture(name)]).await;
        let done = take_all(&bench, &plan).await;
        assert!(
            !done["items"].as_array().unwrap().is_empty() || done["environments"] != 0,
            "{name}: {done}"
        );
    }
    let written = bench.files();
    for secret in [
        "mat-khau-cua-Lan-8x",
        "tok-Zq8-phien-lam-viec",
        "tok-moi-truong-thu-92x",
        "mat-khau-kho-doan-55",
        "bi-mat-cua-app-1234",
        "mat-khau-may-that-31",
        "token-viet-thang-trong-file-88",
        "mat-khau-oauth-91",
        "mat-khau-hopp-thu-33",
        "bi-mat-oauth-hopp-7",
        "mat-khau-thunder-66",
        "mat-khau-db-thunder-9",
        "khoa-moi-truong-55x",
        "khoa-viet-thang-trong-file-23",
        "mat-khau-rieng-tu-61",
    ] {
        assert!(
            !written.contains(secret),
            "{secret} nằm trong file workspace"
        );
    }
}
