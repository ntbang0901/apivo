//! Importing a `.env` file into an environment and updating when the file changes.

use std::{fs, path::PathBuf};

use s1post_service::{AppEvent, ErrorCode};
use serde_json::{Value, json};

use crate::support::{Bench, heard};

struct Watched {
    bench: Bench,
    file: PathBuf,
    environment: String,
}

fn values(text: &str) -> Value {
    let row = |line: &str| {
        let (name, value) = line.split_once('=').unwrap();
        json!({ "name": name, "value": value, "secret": name.ends_with("KEY") })
    };
    text.lines().map(row).collect()
}

impl Watched {
    async fn new(text: &str) -> Self {
        let bench = Bench::new().await;
        let dir = bench.data_dir().parent().unwrap().join("dự án");
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join(".env");
        fs::write(&file, text).unwrap();
        let params = json!({ "id": "a", "sources": [{ "type": "path", "path": file }] });
        let plan = bench.call("import.read", params).await;
        assert_eq!(plan["files"][0]["path"], json!(file));
        let dotenv = json!({ "name": "Máy tôi", "variables": values(text), "watch": true });
        let choice = json!({ "file": plan["files"][0]["id"], "dotenv": dotenv });
        let done = bench
            .call("import.apply", json!({ "id": "a", "choices": [choice] }))
            .await;
        let environment = done["items"][0]["id"].as_str().unwrap().to_owned();
        Self {
            bench,
            file,
            environment,
        }
    }

    async fn call(&self, method: &str) -> Value {
        self.bench
            .call(method, json!({ "environment": self.environment }))
            .await
    }

    async fn state(&self) -> Value {
        self.bench.call("envFile.list", json!({})).await[0]["state"].clone()
    }

    async fn names(&self) -> Vec<String> {
        let item = self
            .bench
            .call("item.read", json!({ "id": self.environment }))
            .await;
        let rows = item["doc"]["variables"].as_array().unwrap().clone();
        rows.iter()
            .map(|row| row["name"].as_str().unwrap().to_owned())
            .collect()
    }

    async fn value(&self, name: &str) -> Value {
        let list = json!({ "environment": self.environment });
        let list = self.bench.call("variables.visible", list).await;
        list.as_array()
            .unwrap()
            .iter()
            .find(|row| row["name"] == name)
            .unwrap()["value"]
            .clone()
    }

    async fn secret(&self, name: &str) -> Value {
        let params = json!({ "scope": self.environment, "name": name });
        self.bench.call("variables.reveal", params).await
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn values_stay_on_this_machine() {
    let here = Watched::new("HOST=http://a.test\nAPI_KEY=rat-kin").await;
    assert_eq!(here.names().await, ["HOST", "API_KEY"]);
    assert_eq!(here.value("HOST").await, "http://a.test");
    assert_eq!(here.secret("API_KEY").await, "rat-kin");
    let files = here.bench.files();
    assert!(
        !files.contains("http://a.test") && !files.contains("rat-kin"),
        "{files}"
    );
    let database = fs::read(here.bench.data_dir().join("s1post.db")).unwrap();
    assert!(!database.windows(7).any(|part| part == b"rat-kin"));
    let log = fs::read(here.bench.data_dir().join("s1post.db-wal")).unwrap_or_default();
    assert!(!log.windows(7).any(|part| part == b"rat-kin"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_changed_file_is_noticed_shown_and_taken_in() {
    let here = Watched::new("HOST=http://a.test\nAPI_KEY=cu\nBO=1").await;
    assert_eq!(here.state().await, "same");
    let mut events = here.bench.app.events();
    fs::write(&here.file, "HOST=http://b.test\nAPI_KEY=moi\nTHEM=x").unwrap();
    heard(&mut events, |event| {
        matches!(event, AppEvent::EnvFilesChanged)
    })
    .await;
    assert_eq!(here.state().await, "changed");
    assert_eq!(
        here.call("envFile.diff").await,
        json!([
            { "name": "HOST", "kind": "changed", "secret": false, "before": "http://a.test", "after": "http://b.test" },
            { "name": "API_KEY", "kind": "changed", "secret": true, "before": null, "after": null },
            { "name": "THEM", "kind": "added", "secret": false, "before": null, "after": "x" },
            { "name": "BO", "kind": "removed", "secret": false, "before": "1", "after": null },
        ])
    );
    let updated = here.call("envFile.update").await;
    assert_eq!(updated["changes"], 4);
    assert_eq!(here.state().await, "same");
    assert_eq!(here.names().await, ["HOST", "API_KEY", "THEM"]);
    assert_eq!(here.value("HOST").await, "http://b.test");
    assert_eq!(here.secret("API_KEY").await, "moi");
    assert!(!here.bench.files().contains("moi"));

    here.bench
        .call("import.undo", json!({ "id": updated["id"] }))
        .await;
    assert_eq!(here.names().await, ["HOST", "API_KEY", "BO"]);
    assert_eq!(here.value("HOST").await, "http://a.test");
    assert_eq!(here.secret("API_KEY").await, "cu");
    assert_eq!(here.state().await, "changed");
}

#[tokio::test(flavor = "multi_thread")]
async fn saving_without_changing_anything_is_not_worth_a_notice() {
    let here = Watched::new("HOST=http://a.test").await;
    fs::write(&here.file, "# ghi chú mới\nHOST=http://a.test\n").unwrap();
    assert_eq!(here.state().await, "same");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_that_is_gone_or_half_written_does_not_lose_the_values() {
    let here = Watched::new("HOST=http://a.test").await;
    fs::write(&here.file, "HOST=http://a.test\nđang gõ dở").unwrap();
    assert_eq!(here.state().await, "changed");
    let params = json!({ "environment": here.environment });
    let error = here.bench.fails("envFile.diff", params.clone()).await;
    assert!(error.message.contains("line 2"), "{}", error.message);
    fs::remove_file(&here.file).unwrap();
    assert_eq!(here.state().await, "missing");
    let error = here.bench.fails("envFile.update", params).await;
    assert_eq!(error.code, ErrorCode::Refused);
    assert_eq!(here.value("HOST").await, "http://a.test");
}

#[tokio::test(flavor = "multi_thread")]
async fn watching_survives_a_restart_and_stops_when_asked() {
    let here = Watched::new("HOST=http://a.test").await;
    let Watched {
        bench,
        file,
        environment,
    } = here;
    let bench = bench.restart().await;
    let here = Watched {
        bench,
        file,
        environment,
    };
    let mut events = here.bench.app.events();
    fs::write(&here.file, "HOST=http://b.test").unwrap();
    heard(&mut events, |event| {
        matches!(event, AppEvent::EnvFilesChanged)
    })
    .await;
    assert_eq!(here.state().await, "changed");
    here.call("envFile.forget").await;
    assert_eq!(here.bench.call("envFile.list", json!({})).await, json!([]));
    assert_eq!(here.value("HOST").await, "http://a.test");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_existing_environment_keeps_what_the_file_does_not_mention() {
    let bench = Bench::new().await;
    let doc = json!({
        "kind": "environment", "name": "Thử",
        "variables": [{ "name": "HOST", "value": "http://chung.test" }, { "name": "KHAC", "value": "1" }],
    });
    let id = bench.add(None, doc).await;
    let params = json!({ "id": "a", "sources": [{ "type": "text", "text": "HOST=http://a.test\nHOST_PASS=kin" }] });
    let plan = bench.call("import.read", params).await;
    let row = &plan["files"][0];
    assert_eq!(row["path"], Value::Null);
    assert_eq!(
        row["environments"][0]["variables"][1],
        json!({ "name": "HOST_PASS", "value": "kin", "secret": true })
    );
    let dotenv = |watch: bool| {
        json!({ "id": "a", "choices": [{ "file": row["id"], "dotenv": {
            "name": "", "into": id, "watch": watch,
            "variables": [
                { "name": "HOST", "value": "http://a.test", "secret": false },
                { "name": "KHAC", "value": "kin-2", "secret": true },
            ],
        } }] })
    };
    let error = bench.fails("import.apply", dotenv(true)).await;
    assert_eq!(error.code, ErrorCode::Refused);
    let doc = |bench: &Value| bench["doc"]["variables"].clone();
    let before = doc(&bench.call("item.read", json!({ "id": id })).await);
    assert_eq!(
        before[0]["value"], "http://chung.test",
        "a failure midway must leave things as they were"
    );
    assert_eq!(before[1]["value"], "1");
    bench.call("import.apply", dotenv(false)).await;
    let after = doc(&bench.call("item.read", json!({ "id": id })).await);
    assert_eq!(
        after[0]["value"], "http://chung.test",
        "the shared value of the whole team is not changed"
    );
    assert_eq!(
        after[1],
        json!({ "name": "KHAC", "value": null, "description": "", "secret": true, "enabled": true })
    );
    assert!(!bench.files().contains("kin-2"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_that_changed_during_the_preview_is_reported_afterwards() {
    let bench = Bench::new().await;
    let file = bench.data_dir().parent().unwrap().join("thử.env");
    fs::write(&file, "HOST=http://a.test").unwrap();
    let params = json!({ "id": "a", "sources": [{ "type": "path", "path": file }] });
    let plan = bench.call("import.read", params).await;
    fs::write(&file, "HOST=http://b.test").unwrap();
    let dotenv = json!({ "name": "Thử", "variables": values("HOST=http://a.test"), "watch": true });
    let choice = json!({ "file": plan["files"][0]["id"], "dotenv": dotenv });
    let done = bench
        .call("import.apply", json!({ "id": "a", "choices": [choice] }))
        .await;
    let environment = done["items"][0]["id"].as_str().unwrap().to_owned();
    let here = Watched {
        bench,
        file,
        environment,
    };
    assert_eq!(here.state().await, "changed");
    assert_eq!(here.call("envFile.diff").await[0]["after"], "http://b.test");
}

#[tokio::test(flavor = "multi_thread")]
async fn undoing_keeps_values_that_were_changed_later() {
    let here = Watched::new("HOST=http://a.test\nCONG=1\nAPI_KEY=cu").await;
    fs::write(&here.file, "HOST=http://b.test\nCONG=2\nAPI_KEY=moi").unwrap();
    let updated = here.call("envFile.update").await;
    for (name, value) in [("HOST", "sửa tay"), ("API_KEY", "kin-sua-tay")] {
        let set = json!({
            "scope": here.environment, "name": name, "value": value, "secret": name == "API_KEY",
        });
        here.bench.call("variables.set", set).await;
    }
    here.bench
        .call("import.undo", json!({ "id": updated["id"] }))
        .await;
    assert_eq!(here.value("HOST").await, "sửa tay");
    assert_eq!(here.value("CONG").await, "1");
    assert_eq!(here.secret("API_KEY").await, "kin-sua-tay");
}

#[tokio::test(flavor = "multi_thread")]
async fn undoing_an_older_update_does_not_take_back_a_newer_one() {
    let here = Watched::new("HOST=http://a.test").await;
    let mut updates = vec![];
    for host in ["b", "c"] {
        fs::write(&here.file, format!("HOST=http://{host}.test")).unwrap();
        updates.push(here.call("envFile.update").await["id"].clone());
    }
    here.bench
        .call("import.undo", json!({ "id": updates[0] }))
        .await;
    assert_eq!(here.value("HOST").await, "http://c.test");
    assert_eq!(here.state().await, "same");
}
