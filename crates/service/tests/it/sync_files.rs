//! Without the files beside documents the other machine cannot run: mock code and data, dataset
//! files, the scan ignore list.

use std::{fs, path::Path};

use s1post_server::testing::TestServer;
use serde_json::json;

use crate::{
    support::Bench,
    sync::{by_hand, find, pair, sync},
};

async fn both(from: &Bench, to: &Bench) -> serde_json::Value {
    sync(from).await;
    sync(to).await
}

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn read(root: &Path, path: &str) -> Option<String> {
    fs::read_to_string(root.join(path)).ok()
}

const CODE: &str = "app.get('/a', (req, res) => res.send('a'));\n\n// orders\napp.get('/b', (req, res) => res.send('b'));\n";

#[tokio::test(flavor = "multi_thread")]
async fn the_code_and_data_of_a_mock_reach_the_other_machine() {
    let server = TestServer::start().await;
    let (an, binh, _) = pair(&server).await;
    let binh = &binh.bench;
    for bench in [&an, binh] {
        by_hand(bench).await;
    }
    let (here, there) = (an.root(), binh.dir().join("tai-ve"));
    let shop = find(&an, "Cửa hàng 📚").await;
    let params = json!({ "from": { "type": "collection", "id": shop }, "code": "stateful" });
    let made = an.call("mock.make", params).await;
    let mock = made["mock"].as_str().unwrap().to_owned();
    let home = fs::read_dir(here.join("mocks"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .file_name()
        .into_string()
        .unwrap();
    let code = format!("mocks/{home}/default.js");
    let data = format!("mocks/{home}/data/users.json");
    write(&here, &code, CODE);
    write(&here, &data, "[\"an\"]\n");
    write(&here, "mocks/_lib/money.js", "module.exports = 1;\n");

    let state = both(&an, binh).await;
    assert_eq!(state["held"], 0, "{state}");
    assert_eq!(read(&there, &code).as_deref(), Some(CODE));
    assert_eq!(read(&there, &data).as_deref(), Some("[\"an\"]\n"));
    assert_eq!(
        read(&there, "mocks/_lib/money.js").as_deref(),
        Some("module.exports = 1;\n")
    );
    let doc = binh.call("item.read", json!({ "id": mock })).await["doc"].clone();
    assert_eq!(doc["scenarios"][0]["code"], CODE, "{doc}");

    // Two machines edit different lines of one code file: merged without asking.
    write(&here, &code, &CODE.replace("send('a')", "send('an')"));
    write(&there, &code, &CODE.replace("send('b')", "send('binh')"));
    sync(&an).await;
    let state = both(binh, &an).await;
    assert_eq!(state["questions"], 0, "{state}");
    let joined = CODE
        .replace("send('a')", "send('an')")
        .replace("send('b')", "send('binh')");
    for root in [&here, &there] {
        assert_eq!(read(root, &code).as_deref(), Some(joined.as_str()));
    }

    // A file removed here is removed there; the code stays.
    fs::remove_file(here.join(&data)).unwrap();
    both(&an, binh).await;
    assert_eq!(read(&there, &data), None);
    assert_eq!(read(&there, &code).as_deref(), Some(joined.as_str()));
}

#[tokio::test(flavor = "multi_thread")]
async fn dataset_files_and_ignored_secrets_reach_the_other_machine() {
    let server = TestServer::start().await;
    let (an, binh, _) = pair(&server).await;
    let binh = &binh.bench;
    for bench in [&an, binh] {
        by_hand(bench).await;
    }
    let (here, there) = (an.root(), binh.dir().join("tai-ve"));
    let csv = "name,city\nLan,Huế\n";
    let ignored = "{\n  \"salt\": \"muoi\",\n  \"ignored\": []\n}\n";
    write(&here, "datasets/files/users.csv", csv);
    fs::write(here.join("datasets/files/icon.bin"), [0u8, 159, 146, 150]).unwrap();
    write(&here, ".s1post-scan", ignored);
    // Hidden files belong to this machine only.
    write(&here, "datasets/files/.draft", "rieng");

    let state = both(&an, binh).await;
    assert_eq!(state["held"], 0, "{state}");
    assert_eq!(
        read(&there, "datasets/files/users.csv").as_deref(),
        Some(csv)
    );
    assert_eq!(
        fs::read(there.join("datasets/files/icon.bin")).unwrap(),
        [0u8, 159, 146, 150]
    );
    assert_eq!(read(&there, ".s1post-scan").as_deref(), Some(ignored));
    assert_eq!(read(&there, "datasets/files/.draft"), None);

    // Deleted on the other machine, this one removes it and can restore it.
    fs::remove_file(there.join("datasets/files/users.csv")).unwrap();
    both(binh, &an).await;
    assert_eq!(read(&here, "datasets/files/users.csv"), None);
    an.call(
        "sync.restoreFile",
        json!({ "path": "datasets/files/users.csv" }),
    )
    .await;
    assert_eq!(
        read(&here, "datasets/files/users.csv").as_deref(),
        Some(csv)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_data_file_too_big_to_send_is_named_and_nothing_is_lost() {
    let server = TestServer::start().await;
    let (an, binh, _) = pair(&server).await;
    let binh = &binh.bench;
    for bench in [&an, binh] {
        by_hand(bench).await;
    }
    let (here, there) = (an.root(), binh.dir().join("tai-ve"));
    let file = "datasets/files/big.csv";
    write(&here, file, "a\n1\n");
    both(&an, binh).await;

    // Larger than what the app reads into memory: cannot be sent, and must not count as deleted.
    let big = "0123456789\n".repeat(1_600_000);
    write(&here, file, &big);
    let state = both(&an, binh).await;
    assert_eq!(state["questions"], 0, "{state}");
    let held = an.call("sync.held", json!({})).await;
    assert_eq!(
        (&held[0]["name"], &held[0]["reason"]),
        (&json!(file), &json!("invalid")),
        "{held}"
    );
    assert_eq!(read(&there, file).as_deref(), Some("a\n1\n"));
    assert_eq!(read(&here, file).map(|text| text.len()), Some(big.len()));

    // Made smaller again, it goes as usual.
    write(&here, file, "a\n2\n");
    let state = both(&an, binh).await;
    assert_eq!(state["held"], 0, "{state}");
    assert_eq!(read(&there, file).as_deref(), Some("a\n2\n"));
}
