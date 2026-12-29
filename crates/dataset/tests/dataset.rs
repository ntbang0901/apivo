//! From a file to its result: load, query, page, export.

use std::{
    collections::HashMap,
    fs,
    path::PathBuf,
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};

use s1post_core::{Scope, Scopes, Variable};
use s1post_dataset::{
    Arranged, Cache, Cell, Files, Format, Generated, Given, Known, Order, Page, Query, ResultStore,
    RowReader, RowsOf, SAMPLE_CSV, ScriptData, Shown, Trouble, TroubleKind, ask, export, generate,
    look, page, shape,
    sql::{self, Bound},
    view_rows,
};
use s1post_runner::{DataRows, DatasetAsked, DatasetQuery, Datasets};
use s1post_store::{ColumnKind, DatasetDoc, ReadOptions, SourceDoc, ViewDoc};
use tempfile::TempDir;

struct Bench {
    home: TempDir,
    cache: Cache,
    results: ResultStore,
    dataset: DatasetDoc,
}

impl Bench {
    fn new() -> Self {
        let home = tempfile::tempdir().unwrap();
        Self {
            cache: Cache::new(home.path().join("cache"), 1 << 30),
            results: ResultStore::new(home.path().join("results")),
            dataset: DatasetDoc::default(),
            home,
        }
    }

    fn add(&mut self, name: &str, file: &str, text: &str) -> PathBuf {
        let path = self.home.path().join(file);
        fs::write(&path, text).unwrap();
        self.source(name, file, ReadOptions::default());
        path
    }

    fn source(&mut self, name: &str, file: &str, read: ReadOptions) {
        self.dataset.sources.push(SourceDoc {
            id: name.into(),
            name: name.into(),
            path: file.into(),
            read,
            ..SourceDoc::default()
        });
    }

    fn run(&self, sql: &str, params: &[Cell]) -> Result<(u64, bool), Trouble> {
        let variable = |name: &str| (name == "city").then(|| "Huế".to_owned());
        let bound = sql::bind(sql, params, &variable, sql::Dialect::Sqlite)?;
        self.ask(sql, &bound)
    }

    fn ask(&self, typed: &str, bound: &Bound) -> Result<(u64, bool), Trouble> {
        let query = Query {
            dataset: &self.dataset,
            files: Files {
                root: self.home.path(),
                outside: &|_| false,
            },
            bound,
            typed,
            timeout: Duration::from_secs(20),
        };
        let stop = Arc::new(AtomicBool::new(false));
        let mut writer = self.results.create("r", 1_000_000, Box::new(|_| {}))?;
        ask(&self.cache, &query, &stop, &mut writer, &mut |_, _, _| {})?;
        writer.finish()
    }

    fn page(&self, sort: Option<(usize, bool)>, filter: &str) -> Page {
        let order = Order {
            sort,
            filter: filter.into(),
        };
        page(
            &self.results.path("r"),
            0,
            1000,
            &order,
            &Arranged::default(),
        )
        .unwrap()
    }

    fn rows(&self, sql: &str) -> Vec<Vec<String>> {
        self.run(sql, &[]).unwrap();
        let page = self.page(None, "");
        (page.page.into_iter())
            .map(|(_, cells)| cells.iter().map(Cell::to_text).collect())
            .collect()
    }
}

#[test]
fn files_join_by_name_with_their_types_and_vietnamese_column_names() {
    let mut bench = Bench::new();
    bench.add(
        "khách",
        "k.csv",
        "mã,thành phố,hoạt động,điểm\n007,Huế,true,9\n008,Đà Nẵng,false,10\n",
    );
    bench.add(
        "don",
        "d.json",
        r#"[{"khach":"007","tien":1500},{"khach":"007","tien":500}]"#,
    );
    let rows = bench.rows(
        "SELECT k.\"mã\", \"hoạt động\", sum(tien) AS tong FROM \"khách\" k JOIN don ON don.khach = k.\"mã\" \
         WHERE \"thành phố\" = {{city}} AND \"hoạt động\" GROUP BY 1, 2",
    );
    assert_eq!(rows, [["007", "true", "2000"]]);
    let kinds: Vec<String> = (shape(&bench.results.path("r")).unwrap().0.into_iter())
        .map(|column| column.kind)
        .collect();
    assert_eq!(kinds, ["text", "boolean", "integer"]);
    // Numbers compare as numbers, not as text.
    assert_eq!(
        bench.rows("SELECT \"mã\" FROM \"khách\" ORDER BY \"điểm\" DESC")[0],
        ["008"]
    );
}

#[test]
fn a_forced_kind_leaves_null_for_what_it_is_not_and_the_preview_agrees() {
    let mut bench = Bench::new();
    let path = bench.home.path().join("e.csv");
    fs::write(
        &path,
        "tien,co\n\"1,5\",true\n2024-01-05,có\n1.2.3,0\n007,FALSE\n-2.5,1\n",
    )
    .unwrap();
    let read = ReadOptions {
        columns: [
            ("Tien".to_owned(), ColumnKind::Number),
            ("co".to_owned(), ColumnKind::Boolean),
        ]
        .into_iter()
        .collect(),
        ..ReadOptions::default()
    };
    bench.source("e", "e.csv", read.clone());

    let loaded = bench.rows("SELECT tien, co FROM e");
    assert_eq!(
        loaded,
        [
            ["", "true"],
            ["", ""],
            ["", "false"],
            ["7", "false"],
            ["-2.5", "true"],
        ]
    );
    let seen = look(&path, &read, &AtomicBool::new(false)).unwrap();
    let shown: Vec<Vec<String>> = (seen.rows.iter())
        .map(|row| row.iter().map(Cell::to_text).collect())
        .collect();
    assert_eq!(shown, loaded);
    assert_eq!(seen.columns[0].kind, "number");
}

#[test]
fn a_result_held_in_memory_is_read_like_any_other_and_leaves_no_file() {
    let mut bench = Bench::new();
    bench.add("khach", "k.csv", "ten\nkín-đáo-lắm\n");
    let folder = bench.home.path().join("results");
    bench.results.hold_in_memory("r").unwrap();

    assert_eq!(bench.rows("SELECT ten FROM khach"), [["kín-đáo-lắm"]]);
    let db = bench.results.path("r");
    assert_eq!(RowReader::open(&db).unwrap().rows, 1);
    assert!(!folder.exists() || fs::read_dir(&folder).unwrap().next().is_none());

    bench.results.remove("r");
    assert!(shape(&db).is_err());
}

#[test]
fn mistakes_name_what_is_wrong_and_where() {
    let mut bench = Bench::new();
    bench.add("khach", "k.csv", "tuoi,ten\n1,a\n");
    for (sql, message, at) in [
        (
            "SELECT tuoy FROM khach",
            "no column named tuoy in khach. Did you mean tuoi?",
            Some(7),
        ),
        (
            "SELECT \"Tên\" FROM khach",
            "no column named Tên in khach. Did you mean ten?",
            Some(7),
        ),
        (
            "SELECT * FROM khachs",
            "no source named khachs. Did you mean khach?",
            Some(14),
        ),
        (
            "SELECT * FROM khach WHERE",
            "the SQL query is incomplete",
            None,
        ),
        (
            "DELETE FROM khach",
            "datasets are read-only; this statement would change data",
            None,
        ),
        (
            "WITH a AS (SELECT 1) DELETE FROM khach",
            "datasets are read-only; this statement would change data",
            None,
        ),
        (
            "SELECT load_extension('x')",
            "function load_extension is not allowed in a dataset",
            None,
        ),
    ] {
        let trouble = bench.run(sql, &[]).unwrap_err();
        assert_eq!(trouble.message, message, "{sql}");
        if at.is_some() {
            assert_eq!(trouble.at, at, "{sql}");
        }
    }
    assert_eq!(bench.rows("SELECT count(*) FROM khach"), [["1"]]);
}

#[test]
fn a_query_runs_over_at_most_ten_sources() {
    let mut bench = Bench::new();
    for at in 0..11 {
        bench.add(&format!("s{at}"), &format!("{at}.csv"), "a\n1\n");
    }
    let names: Vec<String> = (0..11).map(|at| format!("SELECT a FROM s{at}")).collect();
    let trouble = bench.run(&names.join(" UNION "), &[]).unwrap_err();
    assert!(trouble.message.contains("10 sources"), "{trouble}");
    assert_eq!(bench.rows(&names[..10].join(" UNION ALL ")).len(), 10);
}

#[test]
fn a_changed_or_missing_file_and_a_removed_cache_are_noticed() {
    let mut bench = Bench::new();
    let path = bench.add("a", "a.csv", "n\n1\n");
    assert_eq!(bench.rows("SELECT n FROM a"), [["1"]]);
    fs::write(&path, "n\n1\n22\n").unwrap();
    assert_eq!(bench.rows("SELECT n FROM a"), [["1"], ["22"]]);
    fs::remove_dir_all(bench.home.path().join("cache")).unwrap();
    assert_eq!(bench.rows("SELECT n FROM a").len(), 2);
    fs::remove_file(&path).unwrap();
    let trouble = bench.run("SELECT n FROM a", &[]).unwrap_err();
    assert_eq!(trouble.kind, TroubleKind::Missing);
    assert!(
        trouble.message.contains(" not found. It was deleted"),
        "{trouble}"
    );
}

#[test]
fn a_file_outside_the_folder_needs_permission() {
    let mut bench = Bench::new();
    let other = tempfile::tempdir().unwrap();
    let secret = other.path().join("secret.csv");
    fs::write(&secret, "a\n1\n").unwrap();
    bench.source("s", &secret.display().to_string(), ReadOptions::default());
    let trouble = bench.run("SELECT * FROM s", &[]).unwrap_err();
    assert_eq!(trouble.kind, TroubleKind::Refused);
    assert!(
        trouble.message.contains("outside the workspace"),
        "{trouble}"
    );
}

#[test]
fn two_loads_of_one_file_at_once_give_one_copy() {
    let mut bench = Bench::new();
    let text: String = std::iter::once("n\n".to_owned())
        .chain((0..200_000).map(|at| format!("{at}\n")))
        .collect();
    let path = bench.add("a", "a.csv", &text);
    let loads = std::thread::scope(|scope| {
        let load = || {
            let stop = AtomicBool::new(false);
            bench
                .cache
                .load(&path, &ReadOptions::default(), &stop, &mut |_, _| {})
                .unwrap()
        };
        let first = scope.spawn(load);
        let second = scope.spawn(load);
        [first.join().unwrap(), second.join().unwrap()]
    });
    assert_eq!(loads[0].rows, 200_000);
    assert_eq!(loads[0].db, loads[1].db);
    let kept = fs::read_dir(bench.home.path().join("cache")).unwrap();
    let databases = kept
        .filter(|entry| {
            let path = entry.as_ref().unwrap().path();
            path.extension()
                .is_some_and(|end| end == "db" || end == "tmp")
        })
        .count();
    assert_eq!(databases, 1);
    bench.cache.forget(&path, &ReadOptions::default());
    let trouble = bench
        .cache
        .load(
            &path,
            &ReadOptions::default(),
            &AtomicBool::new(true),
            &mut |_, _| {},
        )
        .unwrap_err();
    assert_eq!(trouble.kind, TroubleKind::Stopped);
}

#[test]
fn a_chosen_column_type_replaces_the_guess() {
    let mut bench = Bench::new();
    bench.add("a", "a.csv", "ma,so\n007,1\n,x\n");
    bench.dataset.sources[0].read.columns = [
        ("ma".to_owned(), ColumnKind::Number),
        ("so".to_owned(), ColumnKind::Number),
    ]
    .into();
    assert_eq!(
        bench.rows("SELECT ma, so, ma + 1 FROM a"),
        [["7", "1", "8"], ["", "", ""]]
    );
}

#[test]
fn pages_sort_filter_and_export_what_was_asked() {
    let mut bench = Bench::new();
    bench.add("khach", "k.csv", "ten,so\nHÀ,2\n\"a,\"\"b\",10\n\"\",\n");
    assert_eq!(bench.run("SELECT * FROM khach", &[]).unwrap(), (3, false));
    let db = bench.results.path("r");
    let sorted = bench.page(Some((1, true)), "");
    let order: Vec<u64> = sorted.page.iter().map(|(at, _)| *at).collect();
    assert_eq!(order, [1, 0, 2]);
    let found = bench.page(None, "hà");
    assert_eq!((found.rows, found.found, found.page[0].0), (3, 1, 0));

    let rows = RowReader::open(&db).unwrap();
    assert_eq!(
        rows.row(1).unwrap(),
        [Cell::Text("a,\"b".into()), Cell::Int(10)]
    );
    let written = |format| {
        let out = bench.home.path().join("out");
        let mut exporter = export(&out, format, "khach").unwrap();
        rows.replay(&mut exporter).unwrap();
        assert_eq!(exporter.finish().unwrap(), 3);
        fs::read_to_string(&out).unwrap()
    };
    assert_eq!(
        written(Format::Csv),
        "\u{feff}ten,so\r\nHÀ,2\r\n\"a,\"\"b\",10\r\n\"\",\r\n"
    );
    assert_eq!(
        written(Format::Ndjson).lines().last(),
        Some(r#"{"ten":"","so":null}"#)
    );
    assert!(
        written(Format::Sql).starts_with(r#"INSERT INTO "khach" ("ten", "so") VALUES ('HÀ', 2);"#)
    );
    assert!(written(Format::Json).starts_with("[\n  {"));
}

#[test]
fn the_same_seed_makes_the_same_data() {
    let bench = Bench::new();
    let column = |name: &str, value: &str| Generated {
        name: name.into(),
        value: value.into(),
    };
    let columns = [
        column("id", "{{$row}}"),
        column("ten", "{{$randomFullName}}"),
        column("ma", "KH-{{$row}}"),
    ];
    let made = |columns: &[Generated], seed: u64| {
        let out = bench.home.path().join("g.ndjson");
        let mut exporter = export(&out, Format::Ndjson, "g").unwrap();
        generate(columns, 20, seed, &AtomicBool::new(false), &mut exporter)?;
        exporter.finish()?;
        Ok::<_, s1post_dataset::Trouble>(fs::read_to_string(out).unwrap())
    };
    let first = made(&columns, 3).unwrap();
    assert_eq!(first, made(&columns, 3).unwrap());
    assert_ne!(first, made(&columns, 4).unwrap());
    assert!(first.starts_with(r#"{"id":1,"ten":""#), "{first}");
    assert!(first.contains(r#""ma":"KH-20""#), "{first}");
    let trouble = made(&[column("a", "{{token}}")], 0).unwrap_err();
    assert!(trouble.message.contains("{{token}}"), "{trouble}");
    let trouble = made(&[column("Tên", "a"), column(" tên", "b")], 0).unwrap_err();
    assert_eq!(trouble.message, "two columns are named tên");
}

#[test]
fn a_view_gives_one_data_row_per_line_for_a_run() {
    let mut bench = Bench::new();
    bench.add("k", "k.csv", "ma,ghi_chu,diem\n007,,9\n008,x,10\n");
    bench.dataset.views.push(ViewDoc {
        id: "v".into(),
        name: "trên".into(),
        query: "SELECT * FROM k WHERE diem > ? ORDER BY ma".into(),
        ..ViewDoc::default()
    });
    let scopes = Scopes {
        globals: Scope {
            values: vec![Variable::new("muc", "8")],
            ..Scope::default()
        },
        ..Scopes::default()
    };
    let view = |above: &str| {
        let params = [above.to_owned()];
        let files = Files {
            root: bench.home.path(),
            outside: &|_| false,
        };
        let wanted = RowsOf {
            dataset: &bench.dataset,
            view: "trên",
            params: &params,
        };
        view_rows(
            &bench.cache,
            files,
            &wanted,
            &Known::new(&scopes),
            bench.results.clone(),
            &Arc::default(),
        )
    };

    let rows = view("{{muc}}").unwrap();
    assert_eq!(rows.len(), 2);
    let first = rows.row(0).unwrap();
    assert_eq!(first.get("ma"), Some(&"007".into()));
    assert_eq!(first.get("ghi_chu"), Some(&"".into()));
    assert_eq!(first.get("diem"), Some(&9.into()));

    let none = view("100").unwrap_err();
    assert_eq!(none.message, "view “trên” returned no rows");
}

/// The data of a run lives as long as the run, so a query carrying a secret must not become a file.
#[test]
fn rows_of_a_view_asked_with_a_secret_stay_off_the_disk() {
    let mut bench = Bench::new();
    bench.add("k", "k.csv", "ma\n1\n2\n");
    bench.dataset.views.push(ViewDoc {
        id: "v".into(),
        name: "khóa".into(),
        query: "SELECT ma, ? AS khoa FROM k".into(),
        ..ViewDoc::default()
    });
    let mut secret = Variable::new("khoa", "rat-kin-7");
    secret.kind = Some("secret".into());
    let scopes = Scopes {
        environment: Scope {
            values: vec![secret],
            ..Scope::default()
        },
        ..Scopes::default()
    };
    let named = HashMap::from([("KHOA".to_owned(), "rat-kin-8".to_owned())]);
    for (param, value) in [("{{khoa}}", "rat-kin-7"), ("{{env:KHOA}}", "rat-kin-8")] {
        let wanted = RowsOf {
            dataset: &bench.dataset,
            view: "khóa",
            params: &[param.to_owned()],
        };
        let files = Files {
            root: bench.home.path(),
            outside: &|_| false,
        };

        let rows = view_rows(
            &bench.cache,
            files,
            &wanted,
            &Known::with_named(&scopes, &named),
            bench.results.clone(),
            &Arc::default(),
        )
        .unwrap();

        assert_eq!(rows.row(1).unwrap().get("khoa"), Some(&value.into()));
        let folder = bench.home.path().join("results");
        assert!(!folder.exists() || fs::read_dir(&folder).unwrap().next().is_none());
    }
}

#[test]
fn an_error_never_quotes_a_secret_put_into_the_statement() {
    let mut bench = Bench::new();
    bench.add("k", "k.csv", "ma,chu\n1,a\n");
    let mut secret = Variable::new("khoa", "rat.kin-7");
    secret.kind = Some("secret".into());
    let scopes = Scopes {
        environment: Scope {
            values: vec![secret],
            ..Scope::default()
        },
        ..Scopes::default()
    };
    for typed in [
        "SELECT \"{{khoa}}\" FROM k",
        "SELECT json_extract('{}', {{khoa}}) FROM k",
    ] {
        let bound = Known::new(&scopes).bind(typed, &[]).unwrap();
        let error = bench.ask(typed, &bound).unwrap_err();
        assert!(error.message.contains("****"), "{}", error.message);
        assert!(!error.message.contains("kin-7"), "{}", error.message);
    }
}

#[test]
fn the_sample_has_a_hundred_customers() {
    let mut bench = Bench::new();
    bench.add("khach", "sample-customers.csv", SAMPLE_CSV);
    assert_eq!(
        bench.rows("SELECT count(*), count(DISTINCT id) FROM khach"),
        [["100", "100"]]
    );
    assert!(bench.rows("SELECT phone FROM khach LIMIT 1")[0][0].starts_with("07"));
}

#[test]
fn a_spreadsheet_is_read_sheet_by_sheet() {
    let mut bench = Bench::new();
    fs::write(
        bench.home.path().join("s.xlsx"),
        include_bytes!("data/sales.xlsx"),
    )
    .unwrap();
    bench.source("s", "s.xlsx", ReadOptions::default());
    assert_eq!(
        bench.rows("SELECT \"mã\", tien, ngay FROM s"),
        [
            ["007", "1500", "2026-03-01"],
            ["008", "2.5", "2026-03-02 08:30:00"]
        ]
    );
    bench.source(
        "hang",
        "s.xlsx",
        ReadOptions {
            sheet: Some("Hạng".into()),
            ..ReadOptions::default()
        },
    );
    assert_eq!(
        bench.rows("SELECT hang FROM s JOIN hang ON hang.khach = s.\"mã\""),
        [["vàng"], ["bạc"]]
    );
}

#[test]
fn pages_read_one_after_another_follow_the_order_being_asked_for() {
    let mut bench = Bench::new();
    bench.add("k", "k.csv", "so,chu\n30,a\n10,a\n,a\n21,a\n20,a\n");
    bench.run("SELECT * FROM k", &[]).unwrap();
    let db = bench.results.path("r");
    let arranged = Arranged::default();
    let read = |sort, filter: &str| -> Vec<String> {
        let order = Order {
            sort,
            filter: filter.into(),
        };
        let part = |from| page(&db, from, 2, &order, &arranged).unwrap().page;
        [0, 2, 4]
            .into_iter()
            .flat_map(part)
            .map(|(_, cells)| cells[0].to_text())
            .collect()
    };
    let all = ["30", "10", "", "21", "20"];
    assert_eq!(read(None, ""), all);
    assert_eq!(read(Some((0, false)), ""), ["10", "20", "21", "30", ""]);
    assert_eq!(read(Some((0, true)), ""), ["30", "21", "20", "10", ""]);
    assert_eq!(read(Some((0, true)), "2"), ["21", "20"]);
    assert_eq!(read(None, "2"), ["21", "20"]);
    assert_eq!(read(None, ""), all);
}

#[test]
fn a_filter_on_a_yes_no_column_matches_what_the_table_shows() {
    let mut bench = Bench::new();
    bench.add("k", "k.csv", "ten,hoat_dong\nAn,true\nBình,false\nChi,\n");
    bench.run("SELECT * FROM k", &[]).unwrap();
    let found = |filter: &str| -> Vec<String> {
        (bench.page(None, filter).page)
            .iter()
            .map(|(_, cells)| cells[0].to_text())
            .collect()
    };
    assert_eq!(found("TRUE"), ["An"]);
    assert_eq!(found("fals"), ["Bình"]);
}

#[test]
fn a_whole_number_in_a_decimal_column_is_written_without_a_point() {
    let mut bench = Bench::new();
    bench.add("k", "k.csv", "gia\n10\n10.5\n-3\n");
    assert_eq!(bench.rows("SELECT gia FROM k"), [["10"], ["10.5"], ["-3"]]);
}

#[test]
fn a_keyword_used_as_a_name_is_told_to_be_quoted() {
    let mut bench = Bench::new();
    bench.add("order", "o.csv", "id,group\n1,a\n");
    for (sql, word) in [
        ("SELECT * FROM order", "order"),
        ("SELECT id, group FROM \"order\"", "group"),
    ] {
        let said = bench.run(sql, &[]).unwrap_err().message;
        assert!(said.contains(&format!("\"{word}\"")), "{sql}: {said}");
        assert!(said.contains("keyword"), "{sql}: {said}");
    }
    let said = bench.run("SELECT * FROM 'order'", &[]).unwrap_err().message;
    assert!(!said.contains("Did you mean order"), "{said}");
    assert!(said.contains("\"order\""), "{said}");
}

/// An app killed during a load leaves a partial file behind, hundreds of MB for a large source.
#[test]
fn a_half_built_copy_left_by_a_killed_load_is_swept() {
    let mut bench = Bench::new();
    let cache = bench.home.path().join("cache");
    fs::create_dir_all(&cache).unwrap();
    fs::write(cache.join("dead.77-0.tmp"), "dở").unwrap();
    fs::write(cache.join("busy.78-0.tmp"), "dở").unwrap();
    let held = fs::File::create(cache.join("busy.lock")).unwrap();
    held.lock().unwrap();

    bench.add("k", "k.csv", "a\n1\n");
    bench.rows("SELECT * FROM k");

    assert!(!cache.join("dead.77-0.tmp").exists());
    assert!(
        cache.join("busy.78-0.tmp").exists(),
        "a cache that is being loaded"
    );
}

/// The result of a script lives until the script has read it, so a query carrying a secret must not become a file either.
#[tokio::test]
async fn a_script_asking_with_a_secret_keeps_its_rows_off_the_disk() {
    let mut bench = Bench::new();
    let many: String = (0..1200).map(|at| format!("{at}\n")).collect();
    bench.add("k", "k.csv", &format!("ma\n{many}"));
    let (doc, root) = (bench.dataset.clone(), bench.home.path().to_owned());
    let results = bench.home.path().join("results");
    let data = ScriptData::new(Given {
        find: Box::new(move |_| {
            Ok(Shown {
                id: "d".into(),
                doc: doc.clone(),
                root: root.clone(),
            })
        }),
        cache: {
            let cache = bench.cache.clone();
            Box::new(move || cache.clone())
        },
        store: bench.results.clone(),
        outside: Box::new(|_| false),
        named: HashMap::new(),
    });
    let mut secret = Variable::new("khoa", "rat-kin-7");
    secret.kind = Some("secret".into());
    let asked = |value: &str| DatasetQuery {
        dataset: "d".into(),
        what: DatasetAsked::Sql {
            sql: "SELECT ma, ? AS khoa FROM k".into(),
            source: None,
        },
        params: vec![value.into()],
        scopes: Scopes {
            environment: Scope {
                values: vec![secret.clone()],
                ..Scope::default()
            },
            ..Scopes::default()
        },
    };
    let files = || match fs::read_dir(&results) {
        Ok(entries) => entries.count(),
        Err(_) => 0,
    };

    let kept = data.open(asked("rat-kin-7")).await.result.unwrap();
    assert!(
        !kept.first.done,
        "rows are still unread, so the result is still kept"
    );
    assert_eq!(files(), 0);
    assert_eq!(
        data.next(kept.id).await.unwrap().rows[0]["khoa"],
        "rat-kin-7"
    );

    // A query without secrets still goes to disk as before.
    let open = data.open(asked("thường")).await.result.unwrap();
    assert!(files() > 0);
    data.close(open.id);
}

#[test]
fn a_copied_file_gets_a_name_every_system_can_check_out() {
    assert_eq!(s1post_dataset::safe_name("a/b: c?.csv"), "a-b- c-.csv");
    assert_eq!(
        s1post_dataset::safe_name("<x>|\"y\"*.json"),
        "-x---y--.json"
    );
    assert_eq!(s1post_dataset::safe_name("bảng điểm . "), "bảng điểm");
    assert_eq!(s1post_dataset::safe_name("Con.csv"), "_Con.csv");
    assert_eq!(s1post_dataset::safe_name(".."), "data.csv");
}
#[test]
fn a_number_and_a_text_that_look_the_same_match_whatever_the_column_holds() {
    let mut bench = Bench::new();
    bench.add("vung", "v.csv", "ma,ten\n08,Huế\n28,Vinh\n");
    bench.add(
        "don",
        "d.json",
        r#"[{"id":null,"lan":"x","gia":1},{"id":28,"lan":5,"gia":2.5}]"#,
    );
    let found = |sql: &str, param: Cell| bench.run(sql, &[param]).unwrap().0;
    assert_eq!(found("SELECT * FROM vung WHERE ma = ?", Cell::Int(28)), 1);
    assert_eq!(found("SELECT * FROM vung WHERE ma = ?", Cell::Int(8)), 0);
    let text = |value: &str| Cell::Text(value.into());
    assert_eq!(found("SELECT * FROM don WHERE id = ?", text("28")), 1);
    assert_eq!(found("SELECT * FROM don WHERE gia = ?", text("2.5")), 1);
    assert_eq!(found("SELECT * FROM don WHERE lan = ?", Cell::Int(5)), 1);

    bench
        .run("SELECT id, lan, gia, ma FROM don, vung", &[])
        .unwrap();
    let kinds: Vec<String> = (shape(&bench.results.path("r")).unwrap().0.into_iter())
        .map(|column| column.kind)
        .collect();
    assert_eq!(kinds, ["integer", "text", "number", "text"]);
}

#[test]
fn a_file_with_more_columns_than_a_table_can_hold_is_refused_in_plain_words() {
    let mut bench = Bench::new();
    let line = |count: usize| vec!["a"; count].join(",");
    let path = bench.add("rong", "r.csv", &format!("{0}\n{0}\n", line(2000)));
    let said = bench.run("SELECT 1 FROM rong", &[]).unwrap_err().message;
    assert!(said.contains("1,999 columns"), "{said}");
    let seen = look(&path, &ReadOptions::default(), &AtomicBool::new(false));
    assert_eq!(seen.unwrap_err().message, said);

    bench.add("vua", "v.csv", &format!("{0}\n{0}\n", line(1999)));
    assert_eq!(bench.rows("SELECT * FROM vua")[0].len(), 1999);
    let keys: Vec<String> = (0..2500).map(|at| format!("\"k{at}\":{at}")).collect();
    bench.add("json", "j.json", &format!("[{{{}}}]", keys.join(",")));
    assert_eq!(bench.rows("SELECT * FROM json")[0].len(), 1999);
}

#[test]
fn a_key_with_a_dot_and_a_nested_key_keep_their_own_columns() {
    let mut bench = Bench::new();
    bench.add("a", "a.json", r#"[{"a":{"b":1},"a.b":2}]"#);
    assert_eq!(bench.rows("SELECT * FROM a"), [["1", "2"]]);
}

#[test]
fn a_column_left_of_the_first_heading_is_not_lost() {
    let mut bench = Bench::new();
    fs::write(
        bench.home.path().join("s.xlsx"),
        include_bytes!("data/unnamed.xlsx"),
    )
    .unwrap();
    bench.source("s", "s.xlsx", ReadOptions::default());
    assert_eq!(
        bench.rows("SELECT * FROM s"),
        [["0", "An", "9"], ["1", "Bình", "7"]]
    );
    assert_eq!(bench.rows("SELECT \"column_1\" FROM s")[1], ["1"]);
    // Saved queries written when unnamed columns were called this still run.
    assert_eq!(bench.rows("SELECT \"cột_1\" FROM s")[1], ["1"]);
}

#[test]
fn queries_and_forced_kinds_saved_under_the_former_column_names_still_apply() {
    let mut bench = Bench::new();
    let keys: Vec<String> = (0..2500).map(|at| format!("\"k{at}\":{at}")).collect();
    bench.add("j", "j.json", &format!("[{{{}}}]", keys.join(",")));
    assert_eq!(
        bench.rows("SELECT json_extract(\"khóa_khác\", '$.k2400') FROM j"),
        [["2400"]]
    );
    assert_eq!(
        bench.rows("SELECT json_extract(other_keys, '$.k2400') FROM j"),
        [["2400"]]
    );

    fs::write(bench.home.path().join("c.csv"), "cột_2,,b\nx,008,1\n").unwrap();
    let forced = |name: &str| ReadOptions {
        columns: [(name.to_owned(), ColumnKind::Number)].into(),
        ..ReadOptions::default()
    };
    bench.source("c", "c.csv", ReadOptions::default());
    // A real header keeps the name; the unnamed column had taken the next free one.
    assert_eq!(
        bench.rows("SELECT \"cột_2\", \"cột_2_2\", column_2 FROM c"),
        [["x", "008", "008"]]
    );
    fs::write(bench.home.path().join("f.csv"), "a,\n1,008\n").unwrap();
    bench.source("f", "f.csv", forced("cột_2"));
    assert_eq!(bench.rows("SELECT column_2 FROM f"), [["8"]]);
    assert_eq!(bench.rows("SELECT cột_2 FROM f"), [["8"]]);
    bench.run("SELECT * FROM f", &[]).unwrap();
    let names: Vec<String> = (shape(&bench.results.path("r")).unwrap().0.into_iter())
        .map(|column| column.name)
        .collect();
    assert_eq!(names, ["a", "column_2"]);
}

#[test]
fn asking_about_the_database_itself_is_refused_in_plain_words() {
    let mut bench = Bench::new();
    bench.add("k", "k.csv", "a\n1\n");
    let said = |sql: &str| bench.run(sql, &[]).unwrap_err().message;
    let inside = "a dataset can only query its own sources, not SQLite metadata";
    assert_eq!(said("SELECT * FROM pragma_database_list"), inside);
    assert_eq!(said("SELECT * FROM k, pragma_table_info('k')"), inside);
}

#[test]
fn a_named_parameter_is_answered_with_what_to_write_instead() {
    let mut bench = Bench::new();
    bench.add("k", "k.csv", "ma\n1\n");
    for name in [":ma", "@ma", "$ma"] {
        let sql = format!("SELECT * FROM k WHERE ma = {name}");
        let trouble = bench.run(&sql, &[]).unwrap_err();
        assert_eq!(
            trouble.message,
            format!("parameter {name} is not supported; use ?, $1 or a {{{{ma}}}} variable")
        );
        assert_eq!(trouble.at, Some(27));
    }
}

#[test]
fn a_copy_never_writes_through_a_link_already_in_the_folder() {
    let bench = Bench::new();
    let root = bench.home.path().join("space");
    fs::create_dir_all(root.join("datasets/files")).unwrap();
    let outside = bench.home.path().join("ngoai.csv");
    std::os::unix::fs::symlink(&outside, root.join("datasets/files/k.csv")).unwrap();
    let from = bench.home.path().join("k.csv");
    fs::write(&from, "a\n1\n").unwrap();

    let kept = s1post_dataset::keep_copy(&root, &from, "k.csv").unwrap();

    assert!(!outside.exists());
    assert_eq!(kept, "datasets/files/k-2.csv");
    assert_eq!(fs::read_to_string(root.join(kept)).unwrap(), "a\n1\n");
}
