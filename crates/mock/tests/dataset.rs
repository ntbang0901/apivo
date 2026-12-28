//! Mocks generated from a dataset, and `pm.datasets` in mock code.

mod support;

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use s1post_dataset::{Cache, Given, ResultStore, ScriptData, Shown};
use s1post_mock::{
    DATASET_GONE, DatasetPick, Fetched, Made, PortChoice, dataset_of, dataset_tables, from_source,
};
use s1post_store::{
    DatasetDoc, Doc, MockAnswers, MockFrom, MockHelper, MockMode, MockSourceKind, Place, SourceDoc,
};
use serde_json::{Value, json};
use support::{Shop, send, start, start_with};
use tempfile::TempDir;

fn source(name: &str, path: &str) -> SourceDoc {
    SourceDoc {
        id: format!("nguon-{name}"),
        name: name.into(),
        path: path.into(),
        ..SourceDoc::default()
    }
}

fn add_dataset(shop: &mut Shop, name: &str, sources: Vec<SourceDoc>) -> String {
    let doc = DatasetDoc {
        name: name.into(),
        sources,
        ..DatasetDoc::default()
    };
    shop.workspace
        .add(Doc::Dataset(Box::new(doc)), &Place::default())
        .unwrap()
}

/// A workspace with the dataset "Cửa hàng": table `khach` with 25 rows and table `don hang`.
fn shop() -> (Shop, String) {
    let mut shop = Shop::new(vec![]);
    let root = shop.workspace.root().to_owned();
    let rows: String = (1..=25)
        .map(|at| format!("{at},Khách {at},{}\n", at % 2 == 0))
        .collect();
    fs::write(root.join("khach.csv"), format!("id,ten,vip\n{rows}")).unwrap();
    fs::write(
        root.join("don.json"),
        r#"{"data":[{"ma":"A1","tong":1.5,"ghiChu":null}]}"#,
    )
    .unwrap();
    let id = add_dataset(
        &mut shop,
        "Cửa hàng",
        vec![source("khach", "khach.csv"), source("don hang", "don.json")],
    );
    (shop, id)
}

fn from(reference: &str) -> MockFrom {
    MockFrom {
        kind: MockSourceKind::Dataset,
        source: reference.into(),
        mode: MockMode::Stateful,
        sync: true,
        ..MockFrom::default()
    }
}

fn never(_: &Path) -> bool {
    false
}

fn made(shop: &Shop, reference: &str, outside: &dyn Fn(&Path) -> bool) -> Result<Made, String> {
    let cache = TempDir::new().unwrap();
    let cache = Cache::new(cache.path().join("dem"), 1 << 30);
    let found = dataset_of(&shop.workspace, reference, &never)?;
    let pick: DatasetPick = found.ok_or(DATASET_GONE)?;
    let tables = dataset_tables(&pick, &cache, outside)?;
    let fetched = Fetched::Tables {
        name: pick.name,
        tables,
    };
    from_source(&shop.workspace, &from(reference), &fetched, &never)
}

struct Running {
    live: s1post_mock::Live,
    /// Code `require`s files next to the mock at run time, so the folder has to stay.
    _shop: Shop,
}

async fn run(made: &Made) -> Running {
    let mut shop = Shop::new(vec![]);
    shop.set(|mock| {
        mock.answers = MockAnswers::Code;
        mock.scenarios[0].code = Some(made.main.clone());
        mock.helpers = Some(vec![MockHelper {
            name: "rest".into(),
            code: made.rest.clone(),
        }]);
    });
    let live = start(shop.plan(), PortChoice::Any).await.0;
    Running { live, _shop: shop }
}

async fn call(live: &Running, line: &str, body: &str) -> (u16, Value) {
    let headers = [("Content-Type", "application/json")];
    let answer = send(live.live.port(), line, &headers, body).await;
    let status = answer
        .split(' ')
        .nth(1)
        .and_then(|one| one.parse().ok())
        .unwrap_or(0);
    let body = answer.split_once("\r\n\r\n").map_or("", |(_, body)| body);
    (
        status,
        serde_json::from_str(body).unwrap_or_else(|_| body.into()),
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn every_source_of_a_dataset_becomes_a_resource_of_its_first_rows() {
    let (shop, id) = shop();
    // Pointing by ID, name or file path all gives the same code.
    let by_id = made(&shop, &id, &never).unwrap();
    assert_eq!(by_id.name, "Cửa hàng");
    assert_eq!(made(&shop, "cửa hàng", &never).unwrap().main, by_id.main);
    assert_eq!(
        made(&shop, "datasets/cua-hang.yaml", &never).unwrap().main,
        by_id.main
    );

    let live = run(&by_id).await;
    let (status, all) = call(&live, "GET /khach?limit=100", "").await;
    assert_eq!(status, 200, "{all}");
    let rows = all.as_array().unwrap();
    assert_eq!(rows.len(), 20, "{all}");
    // Column types are kept as the dataset reads them: numbers stay numbers, booleans stay booleans.
    assert_eq!(rows[1], json!({ "id": 2, "ten": "Khách 2", "vip": true }));
    let order = call(&live, "GET /don-hang", "").await.1;
    assert_eq!(order[0]["tong"], 1.5, "{order}");
    assert_eq!(order[0]["ghiChu"], Value::Null, "{order}");
    let (status, added) = call(&live, "POST /khach", r#"{"ten":"Mới"}"#).await;
    assert_eq!(status, 201, "{added}");
    assert_eq!(added["id"], 21);
    live.live.stop().await;
}

#[test]
fn a_dataset_never_copies_a_file_outside_the_workspace_into_code() {
    let (mut shop, _) = shop();
    let outside = shop.workspace.root().parent().unwrap().join("rieng.csv");
    fs::write(&outside, "id,mat\n1,chi-rieng-may-nay\n").unwrap();
    let id = add_dataset(&mut shop, "Lạ", vec![source("rieng", "../rieng.csv")]);
    let refused = made(&shop, &id, &never).unwrap_err();
    assert!(refused.contains("is outside the workspace"), "{refused}");
    // Allowed once the user of this machine has permitted it.
    let allowed = made(&shop, &id, &|_| true).unwrap();
    assert!(allowed.main.contains("chi-rieng-may-nay"));

    let empty = add_dataset(&mut shop, "Trống", vec![]);
    let refused = made(&shop, &empty, &never).unwrap_err();
    assert!(refused.contains("has no sources yet"), "{refused}");
    let found = dataset_of(&shop.workspace, "không có", &never).unwrap();
    assert!(found.is_none());
}

#[test]
fn a_source_file_outside_the_workspace_is_read_only_when_allowed() {
    let shop = Shop::new(vec![]);
    let outside = shop.workspace.root().parent().unwrap().join("ngoai.csv");
    fs::write(&outside, "id,mat\n1,chi-rieng-may-nay\n").unwrap();
    let from = MockFrom {
        kind: MockSourceKind::Rows,
        source: "../ngoai.csv".into(),
        mode: MockMode::Stateful,
        sync: true,
        ..MockFrom::default()
    };
    let refused = from_source(&shop.workspace, &from, &Fetched::Nothing, &never).unwrap_err();
    assert!(refused.contains("is outside the workspace"), "{refused}");
    let real: PathBuf = outside.canonicalize().unwrap();
    let allowed = |file: &Path| file == real;
    let made = from_source(&shop.workspace, &from, &Fetched::Nothing, &allowed).unwrap();
    assert!(made.main.contains("chi-rieng-may-nay"));
}

/// The dataset "Cửa hàng" for code to query, results kept in `home`.
fn script_data(shop: &Shop, home: &Path) -> ScriptData {
    let root = shop.workspace.root().to_owned();
    let found = dataset_of(&shop.workspace, "Cửa hàng", &never).unwrap();
    let pick = found.unwrap();
    let results = ResultStore::new(home.join("kq"));
    let cache = home.join("dem");
    ScriptData::new(Given {
        find: Box::new(move |wanted| {
            assert_eq!(wanted, "Cửa hàng");
            Ok(Shown {
                id: "d".into(),
                doc: pick.doc.clone(),
                root: root.clone(),
            })
        }),
        cache: Box::new(move || Cache::new(cache.clone(), 1 << 30)),
        store: results,
        outside: Box::new(|_| false),
        named: HashMap::new(),
    })
}

const ASKS: &str = "require('http').createServer(async (req, res) => {
  const limit = Number(req.query.tu ?? 0);
  const found = await pm.datasets('Cửa hàng').executeQuery('SELECT ten FROM khach WHERE id > ? ORDER BY id', [limit]);
  const rows = [];
  for await (const row of found.rows) {
    rows.push(row.ten);
    if (rows.length === 3) break;
  }
  res.end(JSON.stringify(rows));
}).listen(process.env.PORT);";

#[tokio::test(flavor = "multi_thread")]
async fn code_queries_a_dataset_with_what_the_request_asked_for() {
    let (mut shop, _) = shop();
    shop.set(|mock| {
        mock.answers = MockAnswers::Code;
        mock.scenarios[0].code = Some(ASKS.into());
    });
    let temp = TempDir::new().unwrap();
    let datasets = script_data(&shop, temp.path());
    let live = start_with(shop.plan(), PortChoice::Any, Some(Arc::new(datasets)))
        .await
        .0;
    for _ in 0..3 {
        let answer = send(live.port(), "GET /?tu=20", &[], "").await;
        assert!(
            answer.ends_with(r#"["Khách 21","Khách 22","Khách 23"]"#),
            "{answer}"
        );
    }
    live.stop().await;
    // Half-read results of the queries do not stay on disk.
    let left = fs::read_dir(temp.path().join("kq")).map_or(0, Iterator::count);
    assert_eq!(left, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn waiting_for_a_dataset_keeps_the_session_of_the_call() {
    let (mut shop, _) = shop();
    let temp = TempDir::new().unwrap();
    let code = "module.exports = async (req, res) => {
      await pm.datasets('Cửa hàng').executeQuery('SELECT 1 AS mot');
      await pm.state.set('của', req.headers['x-mock-session']);
      res.end(await pm.state.get('của'));
    };";
    shop.set(|mock| {
        mock.answers = MockAnswers::Code;
        mock.sessions = true;
        mock.scenarios[0].code = Some(code.into());
    });
    let datasets = script_data(&shop, temp.path());
    let (live, _) = start_with(shop.plan(), PortChoice::Any, Some(Arc::new(datasets))).await;
    let port = live.port();
    let waiting: Vec<_> = (0..30)
        .map(|at| {
            tokio::spawn(async move {
                let session = format!("phien-{at}");
                send(port, "GET /", &[("X-Mock-Session", &session)], "").await
            })
        })
        .collect();
    for one in waiting {
        one.await.unwrap();
    }
    let kept = live.state().unwrap().snapshot();
    assert_eq!(kept.len(), 30, "{kept:?}");
    for (session, values) in &kept {
        assert_eq!(values["của"], json!(session));
    }
    live.stop().await;
}
