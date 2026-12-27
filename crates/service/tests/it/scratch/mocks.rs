//! Mock bằng code mang theo dữ liệu, file dùng chung, `pm.state` và nhật ký của nó.

use super::*;
use crate::mock::http;

const CODE: &str = "const { gia } = require('../_lib/gia');
const mon = require('./data/mon.json');
require('http').createServer(async (req, res) => {
  const lan = ((await pm.state.get('lan')) ?? 0) + 1;
  await pm.state.set('lan', lan);
  res.end(JSON.stringify([mon.ten, gia, lan]));
}).listen(process.env.PORT);";

/// Mock trong khu nháp, đọc một file trong `data/` và một file trong `mocks/_lib/`.
async fn cart(bench: &Bench) -> (Space, String) {
    let scratch = scratch(bench).await;
    let doc = json!({ "kind": "mock", "name": "Giỏ", "port": 0, "answers": "code",
        "scenarios": [{ "name": "default", "default": true, "code": CODE }] });
    let mock = scratch.add(bench, None, doc).await;
    let mocks = PathBuf::from(&scratch.path).join("mocks");
    fs::create_dir_all(mocks.join("gio/data")).unwrap();
    fs::write(mocks.join("gio/data/mon.json"), r#"{"ten":"phở"}"#).unwrap();
    fs::create_dir_all(mocks.join("_lib")).unwrap();
    fs::write(mocks.join("_lib/gia.js"), "exports.gia = 45;\n").unwrap();
    (scratch, mock)
}

async fn asked(bench: &Bench, space: &Space, mock: &str) -> String {
    let params = json!({ "mock": mock });
    let running = space.call(bench, "mock.start", params).await;
    let port = running["port"].as_u64().unwrap();
    let answer = http(port, "GET", "/", &[], "").await.1;
    let body = answer.split_once("\r\n\r\n").unwrap().1;
    body.to_owned()
}

async fn past(bench: &Bench, space: &Space, mock: &str) -> usize {
    let params = json!({ "mock": mock });
    let runs = space.call(bench, "mock.runs", params).await;
    runs.as_array().unwrap().len()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_code_mock_moves_with_everything_it_reads_and_comes_back() {
    let bench = Bench::new().await;
    let (scratch, mock) = cart(&bench).await;
    let contents = bench.call("workspace.scratchContents", json!({})).await;
    assert_eq!(
        (&contents["mocks"], &contents["something"]),
        (&json!(1), &json!(true))
    );
    assert_eq!(asked(&bench, &scratch, &mock).await, r#"["phở",45,1]"#);
    let path = bench.dir().join("nhan");
    let params = json!({ "path": path, "name": "Nhận" });
    let target = space(&bench, "workspace.create", params).await;

    let moved = bench.call("workspace.absorb", everything(&target)).await;

    let now = target.tree(&bench).await["mocks"][0].clone();
    let now = now.as_str().unwrap().to_owned();
    // `pm.state` đếm tiếp từ lần trước, dù mock vẫn đang chạy lúc chuyển.
    assert_eq!(asked(&bench, &target, &now).await, r#"["phở",45,2]"#);
    assert_eq!(past(&bench, &target, &now).await, 2);

    let params = json!({ "receipt": moved["receipt"] });
    bench.call("workspace.unabsorb", params).await;
    assert_eq!(scratch.tree(&bench).await["mocks"], json!([mock]));
    assert_eq!(target.tree(&bench).await["mocks"], json!([]));
    assert!(!path.join("mocks/_lib").exists());
    assert_eq!(asked(&bench, &scratch, &mock).await, r#"["phở",45,3]"#);
    assert_eq!(past(&bench, &scratch, &mock).await, 3);
}

#[tokio::test(flavor = "multi_thread")]
async fn shared_code_already_there_is_kept_and_named() {
    let bench = Bench::new().await;
    cart(&bench).await;
    let path = bench.dir().join("nhan");
    let params = json!({ "path": path, "name": "Nhận" });
    let target = space(&bench, "workspace.create", params).await;
    let theirs = path.join("mocks/_lib");
    fs::create_dir_all(&theirs).unwrap();
    fs::write(theirs.join("gia.js"), "exports.gia = 1;\n").unwrap();

    let moved = bench.call("workspace.absorb", everything(&target)).await;

    assert_eq!(moved["keptFiles"], json!(["mocks/_lib/gia.js"]), "{moved}");
    let text = fs::read_to_string(theirs.join("gia.js")).unwrap();
    assert_eq!(text, "exports.gia = 1;\n");
}
