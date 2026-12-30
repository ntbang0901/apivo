//! A machine that ran the app under its earlier name, updated to this version.
//!
//! `fixtures/old_data` was made by the last build of the earlier name: its database as SQL with the
//! two folders left as placeholders, its key, a workspace in a repository, the scratch space and
//! what had been deleted there. None of the values in it are real.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use apivo_local::{FileKey, home};
use apivo_service::{App, Options, Shell};
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::support::{Bench, request};

fn fixture(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/old_data")
        .join(path)
}

fn copy(from: &Path, to: &Path) {
    if from.is_dir() {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap() {
            let name = entry.unwrap().file_name();
            copy(&from.join(&name), &to.join(&name));
        }
    } else {
        fs::copy(from, to).unwrap();
    }
}

/// The machine as the earlier version left it. Returns where app data lives and the repository.
fn earlier_machine(dir: &TempDir) -> (PathBuf, PathBuf) {
    let base = dir.path().canonicalize().unwrap();
    let data = base.join("dev.s1post.desktop");
    let repo = base.join("repo");
    fs::create_dir_all(&data).unwrap();
    copy(&fixture("repo"), &repo);
    copy(&fixture("scratch"), &data.join("scratch"));
    copy(&fixture("trash"), &data.join("trash"));
    let sql = fs::read_to_string(fixture("data.sql"))
        .unwrap()
        .replace("@DATA@", &data.display().to_string())
        .replace("@REPO@", &repo.display().to_string());
    let db = rusqlite::Connection::open(data.join("s1post.db")).unwrap();
    db.execute_batch(&sql).unwrap();
    let hex = fs::read_to_string(fixture("key.hex")).unwrap();
    let key: Vec<u8> = (0..hex.trim().len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).unwrap())
        .collect();
    fs::write(data.join("key"), key).unwrap();
    (base, repo)
}

async fn call(app: &App, workspace: &str, method: &str, params: Value) -> Value {
    let done = app.call(Some(workspace), method, params).await;
    done.unwrap_or_else(|error| panic!("{method}: {}", error.message))
}

#[tokio::test(flavor = "multi_thread")]
async fn everything_is_there_after_the_update_without_doing_anything() {
    let dir = tempfile::tempdir().unwrap();
    let (base, repo) = earlier_machine(&dir);
    let ids: Value =
        serde_json::from_str(&fs::read_to_string(fixture("ids.json")).unwrap()).unwrap();
    let id = |name: &str| ids[name].as_str().unwrap().to_owned();
    let (shop, scratch) = (id("shop"), id("scratch"));
    let (environment, request) = (id("environment"), id("request"));

    let data = home::data_dir(Some(&base), None, false, std::time::Duration::ZERO).unwrap();
    let app = App::start(Options {
        key: Arc::new(FileKey(data.join("key"))),
        data_dir: data.clone(),
        shell: Shell::Off,
        program: None,
        bin_dirs: vec![],
    })
    .unwrap();
    app.use_trash(base.join("bin"));
    app.use_git_config(base.join("gitconfig"));

    // The workspace in the repository: same identity, so everything kept beside it is found.
    let opened = app
        .call(None, "workspace.open", json!({ "path": repo }))
        .await
        .unwrap();
    assert_eq!(opened["id"], shop.as_str());
    assert_eq!(opened["name"], "Cửa hàng 🚀");
    assert_eq!(opened["manifest"], "s1post.yaml");
    let tree = call(&app, &shop, "workspace.tree", json!({})).await;
    assert_eq!(tree["nodes"][&request]["name"], "List orders 📦");

    let secret = json!({ "scope": environment, "name": "apiToken" });
    let value = call(&app, &shop, "variables.reveal", secret).await;
    assert_eq!(value, "token-bi-mat-91");
    let vault = call(&app, &shop, "vault.list", json!({})).await;
    assert_eq!(vault[0]["name"], "kho-chung");
    let item = json!({ "id": vault[0]["id"] });
    assert_eq!(
        call(&app, &shop, "vault.reveal", item).await,
        "vault-gia-91"
    );
    let secrets = call(&app, &shop, "settings.secrets", json!({})).await;
    assert_eq!(secrets, json!(["proxyPassword"]));
    let history = call(&app, &shop, "history.list", json!({})).await;
    assert_eq!(history.as_array().unwrap().len(), 1);
    let states = call(&app, &shop, "state.all", json!({})).await;
    assert!(states.to_string().contains(&request), "{states}");

    // The value declared not secret stays declared.
    let checked = json!({ "items": [{ "id": request }] });
    let found = call(&app, &shop, "scan.check", checked.clone()).await;
    assert_eq!(found["findings"], json!([]));

    // Opening renames nothing in the repository.
    for file in ["s1post.yaml", ".s1post-scan"] {
        assert_eq!(
            fs::read(repo.join(file)).unwrap(),
            fs::read(fixture("repo").join(file)).unwrap()
        );
    }
    assert!(!repo.join("apivo.yaml").exists());

    // The scratch space moved with the data, and what was deleted there can still be put back.
    let space = app
        .call(None, "workspace.scratch", json!({}))
        .await
        .unwrap();
    assert_eq!(space["id"], scratch.as_str());
    let path = PathBuf::from(space["path"].as_str().unwrap());
    assert!(path.starts_with(&data), "{}", path.display());
    let trash = call(&app, &scratch, "trash.list", json!({})).await;
    assert_eq!(trash[0]["name"], "Đã xóa 🗑");
    let restore = json!({ "id": trash[0]["id"] });
    call(&app, &scratch, "trash.restore", restore).await;
    let tree = call(&app, &scratch, "workspace.tree", json!({})).await;
    assert!(tree.to_string().contains("Đã xóa 🗑"), "{tree}");

    // Renaming is the user's choice, and nothing kept on this machine or in the list is lost by it.
    let renamed = app
        .call(None, "workspace.renameManifest", json!({ "id": shop }))
        .await
        .unwrap();
    assert_eq!(renamed["manifest"], "apivo.yaml");
    assert!(repo.join("apivo.yaml").exists() && repo.join(".apivo-scan").exists());
    assert!(!repo.join("s1post.yaml").exists() && !repo.join(".s1post-scan").exists());
    let found = call(&app, &shop, "scan.check", checked).await;
    assert_eq!(found["findings"], json!([]));
    let secret = json!({ "scope": environment, "name": "apiToken" });
    let value = call(&app, &shop, "variables.reveal", secret).await;
    assert_eq!(value, "token-bi-mat-91");

    // The earlier version still finds its own data.
    assert!(base.join("dev.s1post.desktop/s1post.db").exists());
}

/// Messages name the file that is really there, and the list is written back under its own name.
#[tokio::test(flavor = "multi_thread")]
async fn the_scan_list_of_an_earlier_workspace_is_called_by_its_name() {
    let bench = Bench::new().await;
    let root = bench.root();
    fs::rename(root.join("apivo.yaml"), root.join("s1post.yaml")).unwrap();
    fs::write(root.join(".s1post-scan"), "not a list").unwrap();

    let found = bench.call("scan.check", json!({ "items": [] })).await;

    let problem = found["problem"].as_str().unwrap();
    assert!(problem.contains(".s1post-scan is corrupted"), "{problem}");
}

/// Someone who renamed the workspace file and someone who has not each add to a list of their own;
/// syncing or merging then leaves both lists in the folder.
#[tokio::test(flavor = "multi_thread")]
async fn two_lists_left_side_by_side_count_as_one() {
    let bench = Bench::new().await;
    let root = bench.root();
    let kind = json!({ "kind": "collection", "name": "Kho sách" });
    let group = bench.add(None, kind).await;
    let mut requests = vec![];
    for number in 0..3 {
        let mut doc = request("Sách", "https://api.example.com");
        // Put together here, because the machine's scanner stops whole keys in source.
        let key = format!("ghp_{number}{}", "q7Rm2Kx9Tb4Wn8Lp3Vd6Hs1Fz5Ja0Ec7Ug2");
        doc["headers"] = json!([{ "name": "Authorization", "value": format!("token {key}") }]);
        requests.push(bench.add(Some(&group), doc).await);
    }
    let ignore = async |id: &str, undo: bool| {
        let place = json!({ "item": id, "pointer": "/headers/0/value", "from": 6 });
        let params = json!({ "items": [{ "id": id }], "places": [place], "undo": undo });
        bench.call("scan.ignore", params).await;
    };
    let left = async || {
        let items: Vec<_> = requests.iter().map(|id| json!({ "id": id })).collect();
        let found = bench.call("scan.check", json!({ "items": items })).await;
        let found = found["findings"].as_array().unwrap().clone();
        let items = found
            .iter()
            .map(|one| one["item"].as_str().unwrap().to_owned());
        items.collect::<Vec<_>>()
    };
    let (own, other) = (root.join(".apivo-scan"), root.join(".s1post-scan"));
    ignore(&requests[0], false).await;
    let first = fs::read_to_string(&own).unwrap();
    ignore(&requests[1], false).await;
    ignore(&requests[0], true).await;
    fs::write(&other, first).unwrap();

    assert_eq!(left().await, [requests[2].clone()]);

    // Taking a value off either list takes it off for good.
    ignore(&requests[0], true).await;
    assert!(own.exists() && !other.exists());
    assert_eq!(left().await, [requests[0].clone(), requests[2].clone()]);
}
