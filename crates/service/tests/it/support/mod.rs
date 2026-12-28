pub mod cutting_proxy;
pub mod leaks;
pub mod runs;
pub mod secure;

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use s1post_local::FileKey;
use s1post_service::{ApiError, App, AppEvent, Events, Options, Shell};
use serde_json::{Value, json};
use tempfile::TempDir;

/// App thật chạy trên thư mục tạm, với một workspace trống đang mở.
pub struct Bench {
    pub app: App,
    pub workspace: String,
    dir: TempDir,
}

impl Bench {
    pub async fn new() -> Self {
        Self::with_shell(Shell::Program("/bin/sh".into())).await
    }

    pub async fn with_shell(shell: Shell) -> Self {
        Self::with(|_, options| options.shell = shell).await
    }

    /// `change` nhận thư mục tạm chứa mọi thứ, và sửa cách mở app.
    pub async fn with(change: impl FnOnce(&Path, &mut Options)) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let mut options = options(&dir);
        change(dir.path(), &mut options);
        let app = start(&dir, options);
        let params = json!({ "path": dir.path().join("kho"), "name": "Kho" });
        let info = app.call(None, "workspace.create", params).await.unwrap();
        Self {
            app,
            workspace: info["id"].as_str().unwrap().into(),
            dir,
        }
    }

    /// Tắt app rồi mở lại với cùng dữ liệu.
    pub async fn restart(self) -> Self {
        let Self {
            app,
            workspace,
            dir,
        } = self;
        drop(app);
        let app = start(&dir, options(&dir));
        let params = json!({ "path": dir.path().join("kho") });
        app.call(None, "workspace.open", params).await.unwrap();
        Self {
            app,
            workspace,
            dir,
        }
    }

    pub fn root(&self) -> PathBuf {
        self.dir.path().join("kho")
    }

    /// Thư mục tạm chứa mọi thứ của lần thử này.
    pub fn dir(&self) -> PathBuf {
        self.dir.path().to_owned()
    }

    /// Thư mục đóng vai `~/.aws`.
    pub fn aws(&self) -> PathBuf {
        self.dir.path().join("aws")
    }

    pub fn data_dir(&self) -> PathBuf {
        self.dir.path().join("may-nay")
    }

    pub async fn call(&self, method: &str, params: Value) -> Value {
        let result = self.app.call(Some(&self.workspace), method, params).await;
        result.unwrap_or_else(|error| panic!("{method}: {}", error.message))
    }

    pub async fn fails(&self, method: &str, params: Value) -> ApiError {
        let result = self.app.call(Some(&self.workspace), method, params).await;
        result.expect_err("phải báo lỗi")
    }

    /// Thêm một phần tử vào cuối `parent` và trả về ID của nó.
    pub async fn add(&self, parent: Option<&str>, doc: Value) -> String {
        let params = json!({ "doc": doc, "place": { "parent": parent } });
        let created = self.call("item.create", params).await;
        created["id"].as_str().unwrap().into()
    }

    pub async fn node(&self, id: &str) -> Value {
        let tree = self.call("workspace.tree", json!({})).await;
        tree["nodes"][id].clone()
    }

    pub async fn send(&self, request: Value) -> Value {
        let params = json!({ "send": "gui", "request": request });
        self.call("request.send", params).await
    }

    /// Mọi chữ đang nằm trong các file của workspace.
    pub fn files(&self) -> String {
        let mut text = String::new();
        let mut waiting = vec![self.root()];
        while let Some(dir) = waiting.pop() {
            for entry in fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    waiting.push(path);
                } else {
                    text += &fs::read_to_string(path).unwrap();
                }
            }
        }
        text
    }
}

fn options(dir: &TempDir) -> Options {
    let data_dir = dir.path().join("may-nay");
    Options {
        key: Arc::new(FileKey(data_dir.join("key"))),
        data_dir,
        shell: Shell::Off,
        program: None,
        bin_dirs: vec![],
    }
}

fn start(dir: &TempDir, options: Options) -> App {
    let app = App::start(options).unwrap();
    app.use_trash(dir.path().join("thung-rac"));
    app.use_aws(dir.path().join("aws"));
    app.use_home(dir.path().join("nha"));
    app
}

/// Đợi sự kiện đầu tiên khớp `wanted`.
pub async fn heard(events: &mut Events, wanted: impl Fn(&AppEvent) -> bool) -> AppEvent {
    let search = async {
        loop {
            let envelope = events.next().await.unwrap();
            if wanted(&envelope.event) {
                return envelope.event;
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(10), search)
        .await
        .expect("the event must arrive")
}

pub fn request(name: &str, url: impl Into<String>) -> Value {
    json!({ "kind": "request", "name": name, "method": "GET", "url": url.into() })
}
