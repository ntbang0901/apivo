use std::{fs, path::Path, process::Command};

use serde_json::{Value, json};

use crate::support::{Bench, request};

/// The test's own git configuration: reads and changes nothing of whoever runs it.
const CONFIG: &str =
    "[user]\nname = Người Thử\nemail = thu@example.test\n[init]\ndefaultBranch = main\n";

pub fn git(dir: &Path, config: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "core.quotepath=false"])
        .args(args)
        .env("GIT_CONFIG_GLOBAL", config)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

pub struct Kit {
    pub bench: Bench,
    pub config: std::path::PathBuf,
}

impl Kit {
    pub async fn new() -> Self {
        let bench = Bench::new().await;
        let config = bench.dir().join("gitconfig");
        fs::write(&config, CONFIG).unwrap();
        bench.app.use_git_config(config.clone());
        Self { bench, config }
    }

    pub fn git(&self, args: &[&str]) -> String {
        git(&self.bench.root(), &self.config, args)
    }

    pub async fn status(&self) -> Value {
        self.bench.call("git.status", json!({})).await
    }

    /// Commits every change in the app.
    pub async fn commit(&self, message: &str) -> Value {
        let status = self.status().await;
        let changes = status["changes"].as_array().unwrap();
        let keys: Vec<&Value> = changes
            .iter()
            .filter(|change| change["own"] == true)
            .map(|change| &change["key"])
            .collect();
        self.bench
            .call("git.commit", json!({ "keys": keys, "message": message }))
            .await
    }

    /// A collection with one request, committed.
    pub async fn committed(&self) -> (String, String) {
        self.bench.call("git.init", json!({})).await;
        let collection = self
            .bench
            .add(None, json!({ "kind": "collection", "name": "Cửa hàng" }))
            .await;
        let item = self.bench.add(Some(&collection), order()).await;
        self.commit("Bắt đầu").await;
        (collection, item)
    }

    pub async fn doc(&self, id: &str) -> Value {
        self.bench.call("item.read", json!({ "id": id })).await["doc"].clone()
    }

    pub async fn change(&self, id: &str, change: impl FnOnce(&mut Value)) {
        let mut doc = self.doc(id).await;
        change(&mut doc);
        self.bench
            .call("item.save", json!({ "id": id, "doc": doc }))
            .await;
    }
}

fn order() -> Value {
    let mut doc = request("Tạo đơn 🛒", "https://api.example.test/don");
    doc["headers"] = json!([{ "name": "Accept", "value": "application/json" }]);
    doc["body"] = json!({ "type": "json", "text": "{\n  \"sach\": 1\n}" });
    doc
}

fn only(status: &Value) -> &Value {
    let changes = status["changes"].as_array().unwrap();
    assert_eq!(changes.len(), 1, "{changes:#?}");
    &changes[0]
}

fn summary(change: &Value) -> Vec<String> {
    let parts = change["parts"].as_array().unwrap();
    parts
        .iter()
        .map(|part| {
            let text = |key: &str| part[key].as_str().unwrap_or_default().to_owned();
            format!("{} {} {}", text("part"), text("kind"), text("name"))
                .trim()
                .to_owned()
        })
        .collect()
}

#[tokio::test]
async fn a_folder_outside_git_can_become_a_repository() {
    let kit = Kit::new().await;
    assert_eq!(kit.status().await["state"], "none");
    kit.bench.call("git.init", json!({})).await;
    let status = kit.status().await;
    assert_eq!(status["state"], "ready");
    assert_eq!(status["head"], Value::Null);
    assert_eq!(status["branch"], "main");
    let names: Vec<&str> = status["changes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|change| change["key"].as_str().unwrap())
        .collect();
    assert!(
        names.contains(&".gitignore") && names.contains(&"s1post.yaml"),
        "{names:?}"
    );
    let committed = kit.commit("Đầu tiên").await;
    assert_eq!(committed["items"], 2);
}

#[tokio::test]
async fn changes_are_told_per_request_and_only_chosen_ones_are_committed() {
    let kit = Kit::new().await;
    // The workspace is a subdirectory of a code repository with work in progress.
    let repo = kit.bench.dir();
    git(&repo, &kit.config, &["init", "-q"]);
    fs::write(
        repo.join(".git/info/exclude"),
        "may-nay/\ngitconfig\nthung-rac/\n",
    )
    .unwrap();
    fs::write(repo.join("main.rs"), "fn main() {}\n").unwrap();
    fs::write(repo.join("lib.rs"), "").unwrap();
    git(&repo, &kit.config, &["add", "main.rs", "lib.rs"]);
    git(&repo, &kit.config, &["commit", "-qm", "code"]);
    fs::write(repo.join("main.rs"), "fn main() { todo() }\n").unwrap();
    fs::write(repo.join("lib.rs"), "đã stage sẵn\n").unwrap();
    git(&repo, &kit.config, &["add", "lib.rs"]);

    let collection = kit
        .bench
        .add(None, json!({ "kind": "collection", "name": "Cửa hàng" }))
        .await;
    let item = kit.bench.add(Some(&collection), order()).await;
    kit.commit("Bắt đầu").await;

    kit.change(&item, |doc| {
        doc["headers"] = json!([{ "name": "Accept", "value": "application/json" }, { "name": "X-Trace", "value": "1" }]);
        doc["body"]["text"] = "{\n  \"sach\": 2\n}".into();
    })
    .await;
    let status = kit.status().await;
    let change = only(&status);
    assert_eq!(change["name"], "Tạo đơn 🛒");
    assert_eq!(change["trail"], json!(["Cửa hàng"]));
    assert_eq!(change["action"], "changed");
    assert_eq!(
        summary(change),
        ["headers added X-Trace", "body changed text"]
    );
    assert_eq!(status["stagedOutside"], 1);
    assert_eq!(status["outside"], 2);

    let shown = kit
        .bench
        .call("git.diff", json!({ "key": item, "reveal": false }))
        .await;
    assert!(
        shown["old"].as_str().unwrap().contains("\"sach\": 1"),
        "{shown}"
    );
    assert!(shown["new"].as_str().unwrap().contains("X-Trace"));

    kit.commit("Thêm X-Trace").await;
    let files = git(
        &repo,
        &kit.config,
        &["show", "--name-only", "--format=", "HEAD"],
    );
    assert!(
        files
            .trim()
            .lines()
            .all(|file| file.starts_with("kho/collections/")),
        "{files}"
    );
    assert_eq!(
        git(&repo, &kit.config, &["diff", "--cached", "--name-only"]).trim(),
        "lib.rs"
    );
    assert!(kit.status().await["changes"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn renaming_and_deleting_are_recognised_by_id_and_can_be_committed() {
    let kit = Kit::new().await;
    let (collection, item) = kit.committed().await;
    let gone = kit
        .bench
        .add(Some(&collection), request("Xóa đơn", "https://a.test"))
        .await;
    kit.commit("Thêm").await;

    kit.bench
        .call("item.rename", json!({ "id": item, "name": "Đặt hàng" }))
        .await;
    kit.bench
        .call("item.remove", json!({ "ids": [gone] }))
        .await;
    let status = kit.status().await;
    let actions: Vec<(&str, &str)> = status["changes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|change| {
            (
                change["name"].as_str().unwrap(),
                change["action"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(actions, [("Xóa đơn", "removed"), ("Đặt hàng", "moved")]);
    kit.commit("Đổi tên và xóa").await;
    assert!(
        kit.status().await["changes"].as_array().unwrap().is_empty(),
        "{}",
        kit.git(&["status"])
    );
}

#[tokio::test]
async fn discarding_keeps_the_dropped_version_in_the_trash() {
    let kit = Kit::new().await;
    let (collection, item) = kit.committed().await;
    let extra = kit
        .bench
        .add(Some(&collection), request("Thừa", "https://a.test"))
        .await;
    kit.change(&item, |doc| doc["url"] = "https://moi.test".into())
        .await;
    kit.bench
        .call("item.rename", json!({ "id": item, "name": "Tên mới" }))
        .await;

    let done = kit
        .bench
        .call("git.discard", json!({ "keys": [item, extra] }))
        .await;
    assert_eq!(done["trashed"], 2);
    assert!(
        kit.status().await["changes"].as_array().unwrap().is_empty(),
        "{}",
        kit.git(&["status"])
    );
    assert_eq!(kit.doc(&item).await["url"], "https://api.example.test/don");
    assert_eq!(kit.doc(&item).await["name"], "Tạo đơn 🛒");
    let trash = kit.bench.call("trash.list", json!({})).await;
    let names: Vec<&str> = trash
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["name"].as_str().unwrap())
        .collect();
    assert!(
        names.contains(&"Thừa") && names.contains(&"Tên mới (discarded copy)"),
        "{names:?}"
    );
}

/// Two copies of a repository sharing a bare remote on this machine.
pub async fn pair() -> (Kit, String, std::path::PathBuf) {
    let kit = Kit::new().await;
    let (_, item) = kit.committed().await;
    let remote = kit.bench.dir().join("xa.git");
    git(
        &kit.bench.dir(),
        &kit.config,
        &["init", "-q", "--bare", remote.to_str().unwrap()],
    );
    kit.bench
        .call("git.addRemote", json!({ "url": remote.to_str().unwrap() }))
        .await;
    let pushed = kit.bench.call("git.push", json!({ "job": "j" })).await;
    assert_eq!(pushed["remote"], "origin");
    let other = kit.bench.dir().join("ban-khac");
    git(
        &kit.bench.dir(),
        &kit.config,
        &[
            "clone",
            "-q",
            remote.to_str().unwrap(),
            other.to_str().unwrap(),
        ],
    );
    (kit, item, other)
}

/// A teammate edits the request file and pushes.
fn colleague(kit: &Kit, other: &Path, change: impl Fn(String) -> String) {
    let home = other.join("collections/cua-hang");
    let names = fs::read_dir(&home)
        .unwrap()
        .map(|entry| entry.unwrap().path());
    let file = names
        .filter(|path| !path.ends_with("collection.yaml"))
        .last()
        .unwrap();
    let text = fs::read_to_string(&file).unwrap();
    let next = change(text.clone());
    assert_ne!(text, next);
    fs::write(&file, next).unwrap();
    git(other, &kit.config, &["commit", "-qam", "Đồng nghiệp sửa"]);
    git(other, &kit.config, &["push", "-q"]);
}

#[tokio::test]
async fn changes_to_different_parts_of_one_request_are_merged_on_pull() {
    let (kit, item, other) = pair().await;
    // Adjacent lines cannot merge by line, but can by field.
    colleague(&kit, &other, |text| {
        text.replace("method: GET", "method: PUT")
    });
    kit.change(&item, |doc| doc["url"] = "https://moi.test/don".into())
        .await;
    kit.commit("Đổi địa chỉ").await;

    let refused = kit.bench.fails("git.push", json!({ "job": "j" })).await;
    assert_eq!(refused.detail.unwrap()["trouble"], "Behind");
    let pulled = kit.bench.call("git.pull", json!({ "job": "j" })).await;
    assert_eq!(pulled["conflicts"], 0, "{pulled}");
    let doc = kit.doc(&item).await;
    assert_eq!(
        (doc["method"].as_str(), doc["url"].as_str()),
        (Some("PUT"), Some("https://moi.test/don"))
    );
    assert_eq!(kit.status().await["operation"], Value::Null);
    kit.bench.call("git.push", json!({ "job": "j" })).await;
}

#[tokio::test]
async fn the_same_field_changed_on_both_sides_waits_for_a_choice() {
    for rebase in [false, true] {
        let (kit, item, other) = pair().await;
        if rebase {
            kit.git(&["config", "pull.rebase", "true"]);
        }
        colleague(&kit, &other, |text| {
            text.replace("api.example.test/don", "cua-ho.test")
                .replace("method: GET", "method: PUT")
        });
        kit.change(&item, |doc| doc["url"] = "https://cua-toi.test".into())
            .await;
        kit.commit("Đổi địa chỉ").await;

        let pulled = kit.bench.call("git.pull", json!({ "job": "j" })).await;
        assert_eq!(pulled["conflicts"], 1, "{pulled}");
        // Only that item needs resolving; the rest of the workspace stays usable.
        let status = kit.status().await;
        assert_eq!(status["operation"], if rebase { "rebase" } else { "merge" });
        assert_eq!(kit.bench.node(&item).await["kind"], "request");
        let change = &status["changes"][0];
        assert_eq!(
            (&change["action"], &change["name"], &change["method"]),
            (
                &json!("conflict"),
                &json!("Tạo đơn 🛒"),
                &json!(if rebase { "PUT" } else { "GET" })
            ),
            "{change}"
        );
        let found = kit.bench.call("git.conflicts", json!({})).await;
        let one = &found[0];
        assert_eq!(one["name"], "Tạo đơn 🛒");
        assert_eq!(one["fields"].as_array().unwrap().len(), 1, "{one}");
        assert_eq!(one["fields"][0]["part"], "url");
        assert_eq!(one["fields"][0]["mine"], "https://cua-toi.test");
        assert_eq!(one["fields"][0]["theirs"], "https://cua-ho.test");
        assert_eq!(one["fields"][0]["base"], "https://api.example.test/don");

        let left = kit
            .bench
            .call(
                "git.resolve",
                json!({ "key": one["key"], "choices": { "url": "theirs" } }),
            )
            .await;
        assert_eq!(left["left"], 0);
        let done = kit.bench.call("git.finish", json!({})).await;
        assert_eq!(done["left"], 0);
        let doc = kit.doc(&item).await;
        assert_eq!(
            (doc["method"].as_str(), doc["url"].as_str()),
            (Some("PUT"), Some("https://cua-ho.test"))
        );
        assert_eq!(
            kit.status().await["operation"],
            Value::Null,
            "{}",
            kit.git(&["status"])
        );
    }
}

#[tokio::test]
async fn deleted_on_one_side_and_edited_on_the_other_asks_and_can_be_aborted() {
    let (kit, item, other) = pair().await;
    colleague(&kit, &other, |text| {
        text.replace("method: GET", "method: PUT")
    });
    kit.bench
        .call("item.remove", json!({ "ids": [item] }))
        .await;
    kit.commit("Xóa").await;

    let pulled = kit.bench.call("git.pull", json!({ "job": "j" })).await;
    assert_eq!(pulled["conflicts"], 1);
    let found = kit.bench.call("git.conflicts", json!({})).await;
    assert_eq!(found[0]["deleted"], "mine");
    kit.bench.call("git.abort", json!({})).await;
    assert_eq!(kit.status().await["operation"], Value::Null);

    kit.bench.call("git.pull", json!({ "job": "j" })).await;
    kit.bench
        .call("git.resolve", json!({ "key": item, "side": "theirs" }))
        .await;
    kit.bench.call("git.finish", json!({})).await;
    assert_eq!(kit.doc(&item).await["method"], "PUT");
}

#[tokio::test]
async fn branches_are_listed_created_and_switched() {
    let kit = Kit::new().await;
    let (_, item) = kit.committed().await;
    kit.bench
        .call("git.switch", json!({ "name": "sua-gia", "create": true }))
        .await;
    kit.change(&item, |doc| doc["url"] = "https://nhanh.test".into())
        .await;
    kit.commit("Trên nhánh mới").await;
    kit.bench
        .call("git.switch", json!({ "name": "main", "create": false }))
        .await;
    assert_eq!(kit.doc(&item).await["url"], "https://api.example.test/don");
    let branches = kit.bench.call("git.branches", json!({})).await;
    let names: Vec<&str> = branches
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["main", "sua-gia"]);
    let bad = kit
        .bench
        .fails("git.switch", json!({ "name": "-f", "create": false }))
        .await;
    assert!(bad.message.contains("branch name"), "{}", bad.message);
}

#[tokio::test]
async fn a_commit_without_a_known_author_says_what_to_do() {
    let kit = Kit::new().await;
    fs::write(&kit.config, "[user]\nuseConfigOnly = true\n").unwrap();
    kit.bench.call("git.init", json!({})).await;
    let params = json!({ "keys": ["s1post.yaml"], "message": "a" });
    let error = kit.bench.fails("git.commit", params.clone()).await;
    assert_eq!(error.detail.unwrap()["trouble"], "Identity");
    kit.bench
        .call(
            "git.identity",
            json!({ "name": "An", "email": "an@example.test" }),
        )
        .await;
    kit.bench.call("git.commit", params).await;
    assert_eq!(
        kit.bench.call("git.author", json!({})).await,
        json!({ "name": "An", "email": "an@example.test" })
    );
}

#[tokio::test]
async fn discarding_a_renamed_folder_keeps_what_is_inside_together() {
    let kit = Kit::new().await;
    let (collection, _) = kit.committed().await;
    let folder = kit
        .bench
        .add(
            Some(&collection),
            json!({ "kind": "folder", "name": "Kho" }),
        )
        .await;
    let child = kit
        .bench
        .add(Some(&folder), request("Tồn kho", "https://a.test"))
        .await;
    kit.commit("Thêm kho").await;
    kit.bench
        .call("item.rename", json!({ "id": folder, "name": "Nhà kho" }))
        .await;
    kit.change(&child, |doc| doc["url"] = "https://moi.test".into())
        .await;

    // A request alone cannot return: its old folder is gone.
    let refused = kit
        .bench
        .fails("git.discard", json!({ "keys": [child] }))
        .await;
    assert!(refused.to_string().contains("with its folder"), "{refused}");

    kit.bench
        .call("git.discard", json!({ "keys": [folder] }))
        .await;
    let node = kit.bench.node(&child).await;
    assert_eq!(node["parent"], folder.as_str());
    // Only the folder rename is discarded; the edit inside the request stays.
    assert_eq!(node["url"], "https://moi.test");
    assert_eq!(only(&kit.status().await)["action"], "changed");
}

#[tokio::test]
async fn a_commit_never_splits_a_folder_from_what_is_inside() {
    let kit = Kit::new().await;
    let (collection, _) = kit.committed().await;
    let folder = kit
        .bench
        .add(
            Some(&collection),
            json!({ "kind": "folder", "name": "Kho" }),
        )
        .await;
    let child = kit
        .bench
        .add(Some(&folder), request("Tồn kho", "https://a.test"))
        .await;
    let tracked = || kit.git(&["ls-tree", "-r", "--name-only", "HEAD"]);

    let done = kit
        .bench
        .call("git.commit", json!({ "keys": [child], "message": "Thêm" }))
        .await;
    assert_eq!(done["items"], 2);
    assert!(tracked().contains("kho/folder.yaml"), "{}", tracked());

    kit.bench
        .call("item.rename", json!({ "id": folder, "name": "Nhà kho" }))
        .await;
    let done = kit
        .bench
        .call(
            "git.commit",
            json!({ "keys": [folder], "message": "Đổi tên" }),
        )
        .await;
    assert_eq!(done["items"], 2);
    assert!(!tracked().contains("/kho/"), "{}", tracked());
}

/// The merge request page the app will open.
async fn request_page(kit: &Kit) -> Value {
    kit.bench.call("git.requestPage", json!({})).await
}

#[cfg(unix)]
#[tokio::test]
async fn a_self_hosted_server_tells_where_merge_requests_are_opened() {
    use std::os::unix::fs::PermissionsExt;

    let (kit, item, _) = pair().await;
    assert_eq!(request_page(&kit).await, Value::Null);

    let hook = kit.bench.dir().join("xa.git/hooks/post-receive");
    fs::create_dir_all(hook.parent().unwrap()).unwrap();
    let start =
        "http://git.a.test:81/lab/n/a/-/merge_requests/new?merge_request%5Bsource_branch%5D=";
    let said = format!(
        "#!/bin/sh\necho 'To create a merge request for main, visit:'\necho '  {start}main'\n"
    );
    fs::write(&hook, said).unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    kit.change(&item, |doc| doc["url"] = "https://moi.test/don".into())
        .await;
    kit.commit("Đổi địa chỉ").await;
    kit.bench.call("git.push", json!({ "job": "j" })).await;
    let expected = json!({ "url": format!("{start}main"), "isForm": true });
    assert_eq!(request_page(&kit).await, expected);

    // Another branch reuses what is known; another remote does not.
    kit.bench
        .call("git.switch", json!({ "name": "sua/gia", "create": true }))
        .await;
    let expected = json!({ "url": format!("{start}sua%2Fgia"), "isForm": true });
    assert_eq!(request_page(&kit).await, expected);
    kit.bench
        .call("git.addRemote", json!({ "url": "git@code.a.test:n/a.git" }))
        .await;
    let project = json!({ "url": "https://code.a.test/n/a", "isForm": false });
    assert_eq!(request_page(&kit).await, project);
    fs::write(kit.bench.root().join(".gitlab-ci.yml"), "").unwrap();
    let page = request_page(&kit).await;
    assert_eq!(page["isForm"], true);
    assert!(
        page["url"]
            .as_str()
            .unwrap()
            .starts_with("https://code.a.test/n/a/-/merge_requests/new?"),
        "{page}"
    );
}

/// A branch `sua-gia` with one commit of its own, while standing on `main`.
async fn side_branch(kit: &Kit, item: &str) {
    kit.bench
        .call("git.switch", json!({ "name": "sua-gia", "create": true }))
        .await;
    kit.change(item, |doc| doc["url"] = "https://nhanh.test".into())
        .await;
    kit.commit("Trên nhánh mới").await;
    kit.bench
        .call("git.switch", json!({ "name": "main", "create": false }))
        .await;
}

#[tokio::test]
async fn a_deleted_branch_comes_back_at_the_same_commit() {
    let kit = Kit::new().await;
    let (_, item) = kit.committed().await;
    side_branch(&kit, &item).await;
    let head = kit.git(&["rev-parse", "sua-gia"]);
    let loss = kit
        .bench
        .call("git.branchLoss", json!({ "name": "sua-gia" }))
        .await;
    let expected = json!({ "unmerged": true, "unmergedWithRemote": true, "upstream": null });
    assert_eq!(loss, expected);
    for name in ["main", "khong-co", "-f"] {
        let params = json!({ "name": name, "remote": false, "job": "j" });
        kit.bench.fails("git.deleteBranch", params).await;
    }
    let gone = kit
        .bench
        .call(
            "git.deleteBranch",
            json!({ "name": "sua-gia", "remote": false, "job": "j" }),
        )
        .await;
    assert_eq!(kit.git(&["branch", "--list", "sua-gia"]), "");
    let back = json!({ "name": "sua-gia", "head": gone["head"], "upstream": null, "job": "j" });
    kit.bench.call("git.restoreBranch", back).await;
    assert_eq!(kit.git(&["rev-parse", "sua-gia"]), head);
}

#[tokio::test]
async fn the_branch_on_the_remote_goes_only_when_asked_and_can_be_pushed_back() {
    let kit = Kit::new().await;
    let (_, item) = kit.committed().await;
    let remote = kit.bench.dir().join("remote.git");
    kit.git(&["init", "-q", "--bare", remote.to_str().unwrap()]);
    kit.bench
        .call("git.addRemote", json!({ "url": remote.to_str().unwrap() }))
        .await;
    kit.bench.call("git.push", json!({ "job": "j" })).await;
    side_branch(&kit, &item).await;
    kit.git(&["push", "-q", "-u", "origin", "sua-gia"]);
    let head = kit.git(&["rev-parse", "sua-gia"]);
    let on_remote = || git(&remote, &kit.config, &["branch", "--list", "sua-gia"]);
    let loss = kit
        .bench
        .call("git.branchLoss", json!({ "name": "sua-gia" }))
        .await;
    // While the remote copy stays, deleting the local branch loses nothing.
    let expected = json!({ "unmerged": false, "unmergedWithRemote": true,
        "upstream": "origin/sua-gia" });
    assert_eq!(loss, expected);
    let gone = kit
        .bench
        .call(
            "git.deleteBranch",
            json!({ "name": "sua-gia", "remote": true, "job": "j" }),
        )
        .await;
    assert_eq!(gone["upstream"], "origin/sua-gia");
    assert_eq!(on_remote(), "");
    let back = json!({ "name": "sua-gia", "head": gone["head"], "upstream": "origin/sua-gia",
        "remoteHead": gone["remoteHead"], "job": "j" });
    kit.bench.call("git.restoreBranch", back).await;
    assert_eq!(kit.git(&["rev-parse", "sua-gia"]), head);
    assert!(on_remote().contains("sua-gia"));
    assert_eq!(
        kit.git(&["rev-parse", "--abbrev-ref", "sua-gia@{upstream}"])
            .trim(),
        "origin/sua-gia"
    );

    // Someone else pushed more to that branch, so their commit is not deleted.
    let clone = kit.bench.dir().join("clone");
    let url = remote.to_str().unwrap();
    git(
        &kit.bench.dir(),
        &kit.config,
        &["clone", "-q", "-b", "sua-gia", url, "clone"],
    );
    std::fs::write(clone.join("them.txt"), "x").unwrap();
    git(&clone, &kit.config, &["add", "them.txt"]);
    git(&clone, &kit.config, &["commit", "-qm", "of someone else"]);
    git(&clone, &kit.config, &["push", "-q"]);
    let params = json!({ "name": "sua-gia", "remote": true, "job": "j" });
    kit.bench.fails("git.deleteBranch", params).await;
    assert!(on_remote().contains("sua-gia"));
    assert!(
        kit.git(&["branch", "--list", "sua-gia"])
            .contains("sua-gia")
    );
}

/// A repository with a remote and the branch `sua-gia` pushed there. Returns the remote's folder.
async fn pushed_branch(kit: &Kit) -> std::path::PathBuf {
    let (_, item) = kit.committed().await;
    let remote = kit.bench.dir().join("remote.git");
    kit.git(&["init", "-q", "--bare", remote.to_str().unwrap()]);
    kit.bench
        .call("git.addRemote", json!({ "url": remote.to_str().unwrap() }))
        .await;
    kit.bench.call("git.push", json!({ "job": "j" })).await;
    side_branch(kit, &item).await;
    kit.git(&["push", "-q", "-u", "origin", "sua-gia"]);
    remote
}

/// Someone else pushes one more commit to `sua-gia`.
fn pushed_by_someone_else(kit: &Kit, remote: &Path) {
    let clone = kit.bench.dir().join("clone");
    let url = remote.to_str().unwrap();
    let args = ["clone", "-q", "-b", "sua-gia", url, "clone"];
    git(&kit.bench.dir(), &kit.config, &args);
    fs::write(clone.join("them.txt"), "x").unwrap();
    git(&clone, &kit.config, &["add", "them.txt"]);
    git(&clone, &kit.config, &["commit", "-qm", "of someone else"]);
    git(&clone, &kit.config, &["push", "-q"]);
}

#[tokio::test]
async fn commits_only_the_remote_branch_has_are_warned_about_and_come_back() {
    let kit = Kit::new().await;
    let remote = pushed_branch(&kit).await;
    pushed_by_someone_else(&kit, &remote);
    kit.git(&["fetch", "-q"]);
    // The local commit is merged into `main`, while the new one on the remote is nowhere yet.
    kit.git(&["merge", "-q", "sua-gia"]);
    let theirs = kit.git(&["rev-parse", "origin/sua-gia"]);
    let loss = kit
        .bench
        .call("git.branchLoss", json!({ "name": "sua-gia" }))
        .await;
    let expected = json!({ "unmerged": false, "unmergedWithRemote": true,
        "upstream": "origin/sua-gia" });
    assert_eq!(loss, expected);

    let params = json!({ "name": "sua-gia", "remote": true, "job": "j" });
    let gone = kit.bench.call("git.deleteBranch", params).await;
    let mut back = gone.clone();
    back["name"] = "sua-gia".into();
    back["job"] = "j".into();
    kit.bench.call("git.restoreBranch", back).await;
    let on_remote = git(&remote, &kit.config, &["rev-parse", "sua-gia"]);
    assert_eq!(on_remote, theirs);
}

#[tokio::test]
async fn a_branch_open_in_another_folder_is_left_alone_on_the_remote_too() {
    let kit = Kit::new().await;
    let remote = pushed_branch(&kit).await;
    let other = kit.bench.dir().join("other-tree");
    kit.git(&["worktree", "add", "-q", other.to_str().unwrap(), "sua-gia"]);
    for side in [false, true] {
        let params = json!({ "name": "sua-gia", "remote": side, "job": "j" });
        let error = kit.bench.fails("git.deleteBranch", params).await;
        assert!(error.to_string().contains("another folder"), "{error}");
    }
    let listed = git(&remote, &kit.config, &["branch", "--list", "sua-gia"]);
    assert!(listed.contains("sua-gia"), "{listed}");
}

#[tokio::test]
async fn a_stash_does_not_count_as_keeping_the_commits_of_a_branch() {
    let kit = Kit::new().await;
    let (_, item) = kit.committed().await;
    side_branch(&kit, &item).await;
    kit.git(&["switch", "-q", "sua-gia"]);
    kit.change(&item, |doc| doc["url"] = "https://cat.test".into())
        .await;
    kit.git(&["stash", "push", "-q"]);
    kit.git(&["switch", "-q", "main"]);
    let loss = kit
        .bench
        .call("git.branchLoss", json!({ "name": "sua-gia" }))
        .await;
    assert_eq!(loss["unmerged"], true, "{loss}");
}

#[tokio::test]
async fn undo_follows_the_same_branch_again_even_when_its_name_differs() {
    let kit = Kit::new().await;
    pushed_branch(&kit).await;
    kit.git(&["branch", "-q", "--set-upstream-to=origin/main", "sua-gia"]);
    let params = json!({ "name": "sua-gia", "remote": false, "job": "j" });
    let gone = kit.bench.call("git.deleteBranch", params).await;
    let mut back = gone.clone();
    back["name"] = "sua-gia".into();
    back["job"] = "j".into();
    kit.bench.call("git.restoreBranch", back).await;
    let follows = kit.git(&["rev-parse", "--abbrev-ref", "sua-gia@{upstream}"]);
    assert_eq!(follows.trim(), "origin/main");
}

/// Git refuses to delete a branch in the middle of a rebase, which only shows once the remote one is gone.
#[tokio::test]
async fn a_branch_that_cannot_be_deleted_here_stays_on_the_remote() {
    let kit = Kit::new().await;
    let remote = pushed_branch(&kit).await;
    let head = kit.git(&["rev-parse", "sua-gia"]);
    kit.git(&["switch", "-q", "sua-gia"]);
    kit.git(&[
        "-c",
        "sequence.editor=echo break >",
        "rebase",
        "-q",
        "-i",
        "main",
    ]);
    let params = json!({ "name": "sua-gia", "remote": true, "job": "j" });
    kit.bench.fails("git.deleteBranch", params).await;
    assert_eq!(kit.git(&["rev-parse", "sua-gia"]), head);
    assert_eq!(git(&remote, &kit.config, &["rev-parse", "sua-gia"]), head);
    assert_eq!(kit.git(&["rev-parse", "origin/sua-gia"]), head);
}
