use std::fs;

use serde_json::{Value, json};

use crate::support::{Bench, heard, leaks::assert_not_on_disk};

/// Creates dataset `khach` from a CSV file in the workspace.
async fn customers(bench: &Bench) -> String {
    let data = bench.root().join("datasets/files");
    fs::create_dir_all(&data).unwrap();
    fs::write(
        data.join("khach.csv"),
        "ma,ten,diem\n007,An,10\n008,Bình,30\n009,Chi,\n",
    )
    .unwrap();
    let doc = json!({ "kind": "dataset", "name": "Khách", "sources": [
        { "id": "s1", "name": "khach", "kind": "file", "path": "datasets/files/khach.csv" }
    ], "views": [
        { "id": "v1", "name": "giỏi", "query": "SELECT ten FROM khach WHERE diem > ? ORDER BY diem" }
    ] });
    bench.add(None, doc).await
}

fn texts(page: &Value) -> Vec<Vec<String>> {
    let rows = page["page"].as_array().unwrap();
    rows.iter()
        .map(|row| {
            let cells = row["cells"].as_array().unwrap();
            cells
                .iter()
                .map(|cell| cell["text"].as_str().unwrap().to_owned())
                .collect()
        })
        .collect()
}

#[tokio::test]
async fn a_file_is_previewed_with_the_guessed_read_options() {
    let bench = Bench::new().await;
    let file = bench.dir().join("ngoai.csv");
    fs::write(&file, "ma;ten\n007;An\n").unwrap();

    let look = bench.call("dataset.look", json!({ "path": file })).await;

    assert_eq!(look["options"]["csv"]["delimiter"], ";");
    assert_eq!(look["rows"], json!([["007", "An"]]));
}

#[tokio::test]
async fn a_result_carrying_a_secret_never_reaches_the_disk() {
    let bench = Bench::new().await;
    let id = customers(&bench).await;
    let environment = json!({
        "kind": "environment", "name": "Thật",
        "variables": [{ "name": "khoa", "secret": true }],
    });
    let environment = bench.add(None, environment).await;
    let set = json!({ "scope": environment, "name": "khoa", "value": "kin'lam-9", "secret": true });
    bench.call("variables.set", set).await;

    let sql = "SELECT {{khoa}} AS k, 'x-{{khoa}}' AS trong, ? AS cho FROM khach";
    let answer = bench
        .call(
            "dataset.query",
            json!({ "id": id, "what": { "sql": sql }, "params": ["{{khoa}}"],
                "environment": environment, "job": "j1" }),
        )
        .await;

    assert_eq!(answer["done"], true);
    assert_eq!(texts(&answer)[0], ["kin'lam-9", "x-kin'lam-9", "kin'lam-9"]);
    let read = json!({ "result": answer["result"], "from": 0, "count": 1 });
    let page = bench.call("dataset.rows", read.clone()).await;
    assert_eq!(page["rows"], 3);
    assert_not_on_disk(bench.data_dir(), "kin'lam-9");

    bench
        .call("dataset.close", json!({ "result": answer["result"] }))
        .await;
    bench.fails("dataset.rows", read).await;
}

#[tokio::test]
async fn a_dropped_file_arrives_in_pieces_and_stays_under_its_own_folder() {
    let bench = Bench::new().await;
    let send = |offset: u64, data: &str| {
        let params =
            json!({ "id": "../x", "name": "../../khach.csv", "offset": offset, "data": data });
        bench.call("dataset.upload", params)
    };

    send(0, "YSxiCg==").await;
    let path = send(4, "MSwyCg==").await["path"]
        .as_str()
        .unwrap()
        .to_owned();

    assert!(
        path.starts_with(bench.data_dir().join("datasets/dropped").to_str().unwrap()),
        "{path}"
    );
    assert_eq!(fs::read_to_string(path).unwrap(), "a,b\n1,2\n");
}

#[tokio::test]
async fn a_copied_file_never_overwrites_a_different_one() {
    let bench = Bench::new().await;
    let file = bench.dir().join("khach.csv");
    fs::write(&file, "a\n1\n").unwrap();
    let take = || bench.call("dataset.take", json!({ "path": file }));

    assert_eq!(take().await["path"], "datasets/files/khach.csv");
    assert_eq!(take().await["path"], "datasets/files/khach.csv");
    fs::write(&file, "a\n2\n").unwrap();
    assert_eq!(take().await["path"], "datasets/files/khach-2.csv");
    let first = bench.root().join("datasets/files/khach.csv");
    assert_eq!(fs::read_to_string(first).unwrap(), "a\n1\n");
}

#[tokio::test]
async fn a_view_runs_with_parameters_and_its_rows_are_read_by_page() {
    let bench = Bench::new().await;
    let id = customers(&bench).await;

    let answer = bench
        .call(
            "dataset.query",
            json!({ "id": id, "what": { "view": "giỏi" }, "params": ["5"], "job": "j1" }),
        )
        .await;

    assert_eq!(answer["done"], true);
    assert_eq!(answer["rows"], 2.0);
    assert_eq!(answer["columns"][0]["name"], "ten");
    assert_eq!(texts(&answer), [["An"], ["Bình"]]);

    let page = bench
        .call(
            "dataset.rows",
            json!({ "result": answer["result"], "from": 0, "count": 10,
                "sort": 0, "descending": true, "filter": "" }),
        )
        .await;
    assert_eq!(texts(&page), [["Bình"], ["An"]]);
    assert_eq!(page["columns"], json!(["ten"]));
}

#[tokio::test]
async fn a_source_is_browsed_and_keeps_leading_zeros_and_nulls() {
    let bench = Bench::new().await;
    let id = customers(&bench).await;

    let answer = bench
        .call(
            "dataset.query",
            json!({ "id": id, "what": { "view": "s1" }, "job": "j" }),
        )
        .await;

    assert_eq!(
        texts(&answer),
        [
            ["007", "An", "10"],
            ["008", "Bình", "30"],
            ["009", "Chi", "NULL"]
        ]
    );
    let row = bench
        .call(
            "dataset.row",
            json!({ "result": answer["result"], "index": 2 }),
        )
        .await;
    assert_eq!(row, json!(["009", "Chi", null]));
}

#[tokio::test]
async fn variables_become_values_and_never_sql() {
    let bench = Bench::new().await;
    let id = customers(&bench).await;
    let doc = json!({ "kind": "environment", "name": "Thử", "variables": [
        { "name": "who", "value": "'; DROP TABLE khach --", "enabled": true }
    ] });
    let environment = bench.add(None, doc).await;

    let answer = bench
        .call(
            "dataset.query",
            json!({ "id": id, "environment": environment, "job": "j",
                "what": { "sql": "SELECT {{who}} AS x, count(*) AS n FROM khach" } }),
        )
        .await;

    assert_eq!(texts(&answer), [["'; DROP TABLE khach --", "3"]]);
}

#[tokio::test]
async fn a_statement_that_writes_is_refused_and_a_typo_is_located() {
    let bench = Bench::new().await;
    let id = customers(&bench).await;
    let run = |sql: &str| {
        let params = json!({ "id": id, "what": { "sql": sql }, "job": "j" });
        bench.fails("dataset.query", params)
    };

    let refused = run("DELETE FROM khach").await;
    assert_eq!(
        refused.message,
        "datasets are read-only, this statement would change data"
    );
    let typo = run("SELECT tenn FROM khach").await;
    let trouble = &typo.detail.unwrap()["trouble"];
    assert_eq!(trouble["at"], 7);
    assert!(
        typo.message.ends_with("Did you mean ten?"),
        "{}",
        typo.message
    );

    bench.call("dataset.shape", json!({ "id": id })).await;
    let checked = bench
        .call(
            "dataset.check",
            json!({ "id": id, "sql": "SELECT * FROM khachs" }),
        )
        .await;
    assert_eq!(checked["kind"], "sql");
}

#[tokio::test]
async fn a_result_is_written_to_the_format_asked_for() {
    let bench = Bench::new().await;
    let id = customers(&bench).await;
    let answer = bench
        .call(
            "dataset.query",
            json!({ "id": id, "what": { "view": "khach" }, "job": "j" }),
        )
        .await;
    let path = bench.dir().join("ra.json");

    let saved = bench
        .call(
            "dataset.save",
            json!({ "result": answer["result"], "path": path, "format": "json" }),
        )
        .await;

    assert_eq!(saved["rows"], 3.0);
    let written: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(written[0], json!({ "ma": "007", "ten": "An", "diem": 10 }));

    bench
        .call("dataset.close", json!({ "result": answer["result"] }))
        .await;
    let gone = bench
        .fails(
            "dataset.rows",
            json!({ "result": answer["result"], "from": 0, "count": 1 }),
        )
        .await;
    assert_eq!(
        gone.message,
        "this result was discarded; run the query again"
    );
}

#[tokio::test]
async fn the_shape_says_which_source_is_ready_missing_or_not_trusted() {
    let bench = Bench::new().await;
    let id = customers(&bench).await;
    let outside = bench.dir().join("kin.csv");
    fs::write(&outside, "k\n1\n").unwrap();
    let mut doc = bench.call("item.read", json!({ "id": id })).await["doc"].clone();
    doc["sources"].as_array_mut().unwrap().extend([
        json!({ "id": "s2", "name": "kin", "kind": "file", "path": outside }),
        json!({ "id": "s3", "name": "mat", "kind": "file", "path": "datasets/files/mat.csv" }),
    ]);
    let shape = || bench.call("dataset.shape", json!({ "id": id, "doc": doc }));

    let sources = shape().await["sources"].clone();
    assert_eq!(sources[0]["status"], "ready");
    assert_eq!(sources[0]["rows"], 3);
    assert_eq!(sources[0]["inside"], true);
    assert_eq!(sources[1]["status"], "untrusted");
    assert_eq!(sources[2]["status"], "missing");

    bench
        .call("dataset.trust", json!({ "path": outside }))
        .await;
    let trusted = shape().await;
    assert_eq!(trusted["sources"][1]["status"], "ready");
    assert_eq!(trusted["sources"][1]["inside"], false);
}

#[tokio::test]
async fn datasets_with_a_lost_or_blocked_file_are_listed_without_opening_them() {
    let bench = Bench::new().await;
    customers(&bench).await;
    let outside = bench.dir().join("rieng.csv");
    fs::write(&outside, "a\n1\n").unwrap();
    let doc = |name: &str, path: &str| {
        json!({ "kind": "dataset", "name": name, "sources": [
            { "id": "s1", "name": "a", "kind": "file", "path": path }
        ] })
    };
    let lost = bench
        .add(None, doc("Mất", "datasets/files/khong-co.csv"))
        .await;
    let blocked = bench
        .add(None, doc("Ngoài", outside.to_str().unwrap()))
        .await;

    let broken = bench.call("dataset.broken", json!({})).await;

    let told: Vec<(&str, &str)> = broken
        .as_array()
        .unwrap()
        .iter()
        .map(|one| {
            (
                one["id"].as_str().unwrap(),
                one["message"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(told.len(), 2, "{told:?}");
    let said = |id: &str| told.iter().find(|one| one.0 == id).unwrap().1;
    assert!(said(&lost).contains("cannot find the file datasets/files/khong-co.csv"));
    assert!(said(&blocked).contains("has not been allowed"));
}

#[tokio::test]
async fn a_data_file_changed_outside_the_app_is_announced() {
    let bench = Bench::new().await;
    customers(&bench).await;
    let mut events = bench.app.events();

    fs::write(bench.root().join("datasets/files/khach.csv"), "ma\n1\n").unwrap();

    heard(&mut events, |event| {
        serde_json::to_value(event).unwrap()["type"] == "dataFilesChanged"
    })
    .await;
}

#[tokio::test]
async fn the_yaml_text_is_saved_as_typed_and_a_wrong_line_is_named() {
    let bench = Bench::new().await;
    let id = customers(&bench).await;
    let read = bench.call("dataset.text", json!({ "id": id })).await;
    let text = read["text"].as_str().unwrap();

    let broken = format!("{text}views: [\n");
    let error = bench
        .fails(
            "dataset.saveText",
            json!({ "id": id, "text": broken, "revision": read["revision"] }),
        )
        .await;
    assert!(error.message.starts_with("line "), "{}", error.message);

    let commented = format!("# ghi chú\n{text}");
    bench
        .call(
            "dataset.saveText",
            json!({ "id": id, "text": commented, "revision": read["revision"] }),
        )
        .await;
    let again = bench.call("dataset.text", json!({ "id": id })).await;
    assert_eq!(again["text"], commented.as_str());
}

#[tokio::test]
async fn renaming_a_source_renames_it_in_the_views() {
    let bench = Bench::new().await;
    let id = customers(&bench).await;
    let doc = bench.call("item.read", json!({ "id": id })).await["doc"].clone();
    let usage = bench
        .call("dataset.usage", json!({ "id": id, "part": "s1" }))
        .await;
    assert_eq!(usage["views"], json!(["giỏi"]));

    let renamed = bench
        .call(
            "dataset.renameSource",
            json!({ "doc": doc, "source": "s1", "name": "khách hàng" }),
        )
        .await;

    assert_eq!(renamed["sources"][0]["name"], "khách hàng");
    assert_eq!(
        renamed["views"][0]["query"],
        "SELECT ten FROM \"khách hàng\" WHERE diem > ? ORDER BY diem"
    );
}

#[tokio::test]
async fn a_preview_of_the_rows_of_a_run_hides_secrets() {
    let bench = Bench::new().await;
    let id = customers(&bench).await;
    let environment = json!({
        "kind": "environment", "name": "Thật",
        "variables": [{ "name": "khoa", "secret": true }],
    });
    let environment = bench.add(None, environment).await;
    let set = json!({ "scope": environment, "name": "khoa", "value": "kin-lam-9", "secret": true });
    bench.call("variables.set", set).await;
    let doc = json!({
        "name": "Khách", "description": "", "sources": [],
        "views": [{ "id": "v", "name": "v", "description": "", "query": "SELECT 'x-{{khoa}}' AS khoa" }],
    });

    let from = json!({ "dataset": id, "view": "v" });
    let ask = json!({ "from": from, "doc": doc, "environment": environment });
    let look = bench.call("dataset.preview", ask).await;

    assert_eq!(look["rows"], json!([["x-****"]]));
}

/// A view may come from someone else's workspace, and their script could send its result away.
#[tokio::test]
async fn a_view_cannot_read_the_environment_of_this_machine() {
    let bench = Bench::new().await;
    let id = customers(&bench).await;

    let sql = "SELECT {{env:PATH}} AS duong_dan";
    let error = bench
        .fails(
            "dataset.query",
            json!({ "id": id, "what": { "sql": sql }, "params": [], "job": "j" }),
        )
        .await;

    assert_eq!(error.message, "không có biến nào tên env:PATH");
}

#[tokio::test]
async fn the_rows_of_a_run_are_previewed_from_the_text_being_edited() {
    let bench = Bench::new().await;
    let id = customers(&bench).await;
    let from = json!({ "dataset": id, "view": "thu", "params": ["x"] });
    let doc = json!({
        "name": "Khách", "description": "",
        "sources": [{ "id": "s", "name": "khach", "kind": "file", "path": "datasets/files/khach.csv" }],
        "views": [{ "id": "thu", "name": "Thử", "description": "", "query": "SELECT ? AS cho" }],
    });

    let ask = json!({ "from": from, "doc": doc });
    let look = bench.call("dataset.preview", ask).await;

    assert_eq!(look["columns"], json!(["cho"]));
    assert_eq!(look["rows"], json!([["x"]]));
    assert_eq!(look["total"], 1);
    let error = bench
        .fails("dataset.preview", json!({ "from": from }))
        .await;
    assert!(error.message.contains("thu"), "{}", error.message);
}

#[tokio::test]
async fn generated_data_is_previewed_then_written_with_the_same_rows() {
    let bench = Bench::new().await;
    let columns = json!([
        { "name": "stt", "value": "{{$row}}" },
        { "name": "ten", "value": "{{$randomFirstName}}" }
    ]);
    let ask = |name: Value| json!({ "columns": columns, "rows": 50, "seed": 7, "name": name });

    let preview = bench.call("dataset.generate", ask(Value::Null)).await;
    let written = bench.call("dataset.generate", ask(json!("sinh.csv"))).await;
    let again = bench.call("dataset.generate", ask(json!("sinh.csv"))).await;
    assert_eq!(written["path"], "datasets/files/sinh.csv");
    assert_eq!(again["path"], "datasets/files/sinh-2.csv");

    assert_eq!(preview["preview"].as_array().unwrap().len(), 10);
    assert_eq!(preview["preview"], written["preview"]);
    let file = fs::read_to_string(bench.root().join("datasets/files/sinh.csv")).unwrap();
    assert_eq!(file.lines().count(), 51);
}

#[tokio::test]
async fn cancelled_generation_leaves_no_file_behind() {
    let bench = Bench::new().await;
    let columns = json!([{ "name": "ten", "value": "{{$randomFullName}}" }]);
    let ask = json!({ "columns": columns, "rows": 1_000_000, "name": "sinh.csv", "job": "j" });

    let cancel = async {
        while fs::read_dir(bench.root().join("datasets/files")).is_err() {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
        bench.call("dataset.cancel", json!({ "job": "j" })).await
    };
    let (error, _) = tokio::join!(bench.fails("dataset.generate", ask), cancel);

    assert_eq!(error.message, "canceled");
    let left = fs::read_dir(bench.root().join("datasets/files")).unwrap();
    assert_eq!(left.count(), 0);
}

#[tokio::test]
async fn generated_rows_can_be_saved_outside_as_sql_for_a_database() {
    let bench = Bench::new().await;
    let columns = json!([
        { "name": "stt", "value": "{{$row}}" },
        { "name": "ten", "value": "O'Hara" }
    ]);
    let to = bench.dir().join("khach.sql");

    let made = bench
        .call(
            "dataset.generate",
            json!({ "columns": columns, "rows": 2, "seed": 7, "to": to }),
        )
        .await;

    assert_eq!(made["path"], json!(to));
    let written = fs::read_to_string(&to).unwrap();
    assert!(written.contains(r#"INSERT INTO "khach""#), "{written}");
    assert!(written.contains("'O''Hara'"), "{written}");
}

#[tokio::test]
async fn the_sample_dataset_is_ready_to_query() {
    let bench = Bench::new().await;

    let made = bench.call("dataset.sample", json!({})).await;
    let answer = bench
        .call(
            "dataset.query",
            json!({ "id": made["id"], "what": { "view": "London customers" }, "job": "j" }),
        )
        .await;

    assert!(answer["rows"].as_f64().unwrap() > 0.0);
}
