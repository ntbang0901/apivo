use std::path::Path;

use rusqlite::Connection;
use s1post_local::{Db, HistoryFilter, HistoryOutcome, Key, NewHistory, SentAddress};
use serde_json::json;

fn sent(url: &str) -> NewHistory {
    NewHistory {
        at: 1,
        name: "Lấy khách".into(),
        method: "GET".into(),
        url: url.into(),
        status: Some(200),
        elapsed: Some(12.5),
        size: Some(3),
        source: "send".into(),
        request: json!({ "url": url }),
        report: json!({ "status": 200 }),
        body: b"abc".to_vec(),
        ..NewHistory::default()
    }
}

fn ids(db: &Db, filter: HistoryFilter) -> Vec<i64> {
    let entries = db.history("w", &filter).unwrap();
    entries.iter().map(|entry| entry.id).collect()
}

fn all(db: &Db) -> Vec<i64> {
    ids(db, HistoryFilter::default())
}

fn written(dir: &Path) -> Vec<u8> {
    std::fs::read_dir(dir)
        .unwrap()
        .flat_map(|entry| std::fs::read(entry.unwrap().path()).unwrap())
        .collect()
}

fn has(bytes: &[u8], text: &str) -> bool {
    bytes
        .windows(text.len())
        .any(|part| part == text.as_bytes())
}

#[test]
fn lists_newest_first_and_loads_older_pages() {
    let db = Db::in_memory().unwrap();
    for number in 0..5 {
        db.add_history("w", &sent(&format!("https://a.test/{number}")))
            .unwrap();
    }
    db.add_history("khac", &sent("https://b.test")).unwrap();
    let page = |before| {
        let filter = HistoryFilter {
            before,
            limit: Some(2),
            ..HistoryFilter::default()
        };
        db.history("w", &filter).unwrap()
    };
    let first = page(None);
    assert_eq!(first[0].url, "https://a.test/4");
    assert_eq!(page(Some(first[1].id))[0].url, "https://a.test/2");
}

#[test]
fn search_ignores_letter_case_and_vietnamese_marks() {
    let db = Db::in_memory().unwrap();
    db.add_history("w", &sent("https://a.test/Orders?tl=50%25"))
        .unwrap();
    db.add_history("w", &sent("https://a.test/kh%C3%A1ch"))
        .unwrap();
    let find = |text: &str| {
        let filter = HistoryFilter {
            text: Some(text.into()),
            ..HistoryFilter::default()
        };
        ids(&db, filter).len()
    };
    assert_eq!(find("orders"), 1);
    assert_eq!(find("lay KHACH"), 2);
    assert_eq!(find("lấy"), 2);
    assert_eq!(find("/khách"), 1);
    // The words may be anywhere, as long as all are there.
    assert_eq!(find("  orders   lay "), 1);
    assert_eq!(find("orders khong-co"), 0);
    assert_eq!(find("50%"), 1);
    assert_eq!(find("_"), 0);
    assert_eq!(find("   "), 2);
}

#[test]
fn filters_combine() {
    let db = Db::in_memory().unwrap();
    let add = |method: &str, status: Option<u16>, item: Option<&str>| {
        let new = NewHistory {
            method: method.into(),
            status,
            item: item.map(str::to_owned),
            ..sent("https://a.test")
        };
        db.add_history("w", &new).unwrap()
    };
    let ok = add("GET", Some(200), Some("a"));
    let moved = add("POST", Some(302), Some("b"));
    let missing = add("GET", Some(404), Some("a"));
    let broken = add("GET", Some(503), None);
    let lost = add("GET", None, Some("c"));
    db.keep_history("w", &[missing, lost], true).unwrap();
    let outcome = |outcome| {
        let filter = HistoryFilter {
            outcome: Some(outcome),
            ..HistoryFilter::default()
        };
        ids(&db, filter)
    };
    assert_eq!(outcome(HistoryOutcome::Success), [moved, ok]);
    assert_eq!(outcome(HistoryOutcome::ClientError), [missing]);
    assert_eq!(outcome(HistoryOutcome::ServerError), [broken]);
    assert_eq!(outcome(HistoryOutcome::NoResponse), [lost]);
    let filter = HistoryFilter {
        items: Some(vec!["a".into(), "b".into()]),
        method: Some("GET".into()),
        ..HistoryFilter::default()
    };
    assert_eq!(ids(&db, filter.clone()), [missing, ok]);
    let filter = HistoryFilter {
        kept: Some(true),
        ..filter
    };
    assert_eq!(ids(&db, filter), [missing]);
    let filter = HistoryFilter {
        item: Some("a".into()),
        ..HistoryFilter::default()
    };
    assert_eq!(ids(&db, filter), [missing, ok]);
}

#[test]
fn opens_again_with_its_body() {
    let db = Db::in_memory().unwrap();
    let new = NewHistory {
        parent: Some("folder".into()),
        ..sent("https://a.test")
    };
    let id = db.add_history("w", &new).unwrap();
    let detail = db.history_detail("w", id).unwrap().unwrap();
    assert_eq!(detail.request, json!({ "url": "https://a.test" }));
    assert_eq!(detail.parent.as_deref(), Some("folder"));
    assert!(!detail.sealed);
    assert_eq!(db.history_body(id).unwrap().unwrap(), b"abc");
    // A window of another workspace cannot read or delete.
    assert!(db.history_detail("khac", id).unwrap().is_none());
    db.remove_history("khac", &[id]).unwrap();
    assert_eq!(all(&db), [id]);
}

#[test]
fn the_exact_request_is_unreadable_without_the_key() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::open(&dir.path().join("s1post.db")).unwrap();
    let key = Key::random().unwrap();
    let id = db.add_history("w", &sent("https://a.test")).unwrap();
    assert_eq!(db.exact_history_request(&key, id).unwrap(), None);
    let exact = json!({ "auth": { "password": "go-thang-vao-day" } });
    db.seal_history_request(&key, id, &exact).unwrap();
    assert!(db.history_detail("w", id).unwrap().unwrap().sealed);
    assert_eq!(db.exact_history_request(&key, id).unwrap(), Some(exact));
    let other = Key::random().unwrap();
    assert!(db.exact_history_request(&other, id).is_err());
    assert!(!has(&written(dir.path()), "go-thang-vao-day"));
}

#[test]
fn removed_entries_come_back_until_they_are_purged() {
    let db = Db::in_memory().unwrap();
    let ids: Vec<i64> = (0..3)
        .map(|_| db.add_history("w", &sent("https://a.test")).unwrap())
        .collect();
    db.remove_history("w", &ids[..2]).unwrap();
    assert_eq!(all(&db), [ids[2]]);
    assert!(db.history_detail("w", ids[0]).unwrap().is_none());
    db.purge_history(0).unwrap();
    db.restore_history("w", &ids[..1]).unwrap();
    assert_eq!(all(&db), [ids[2], ids[0]]);
    assert_eq!(db.history_body(ids[0]).unwrap().unwrap(), b"abc");
    db.purge_history(i64::MAX).unwrap();
    db.restore_history("w", &ids).unwrap();
    assert_eq!(all(&db), [ids[2], ids[0]]);
    assert_eq!(db.history_body(ids[1]).unwrap(), None);
}

#[test]
fn deleted_responses_do_not_stay_in_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::open(&dir.path().join("s1post.db")).unwrap();
    let new = NewHistory {
        body: b"token-trong-response ".repeat(4000),
        ..sent("https://a.test")
    };
    db.add_history("w", &new).unwrap();
    assert!(has(&written(dir.path()), "token-trong-response"));
    assert!(db.history_usage("w").unwrap().bytes > 80_000);
    db.clear_history("w").unwrap();
    assert!(!has(&written(dir.path()), "token-trong-response"));
    assert_eq!(db.history_usage("w").unwrap().bytes, 0);
}

#[test]
fn trimming_spares_what_the_user_kept() {
    let db = Db::in_memory().unwrap();
    let ids: Vec<i64> = (0..6)
        .map(|_| db.add_history("w", &sent("https://a.test")).unwrap())
        .collect();
    db.keep_history("w", &ids[..1], true).unwrap();
    db.trim_history("w", 9).unwrap();
    assert_eq!(all(&db).len(), 6);
    db.trim_history("w", 2).unwrap();
    assert_eq!(all(&db), [ids[5], ids[4], ids[0]]);
    let usage = db.history_usage("w").unwrap();
    assert_eq!((usage.count, usage.kept), (3, 1));
    db.clear_history("w").unwrap();
    assert_eq!(all(&db), [ids[0]]);
}

#[test]
fn entries_from_an_older_app_can_be_searched() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("s1post.db");
    let old = Connection::open(&path).unwrap();
    old.execute_batch(include_str!("../src/schema/1.sql"))
        .unwrap();
    old.execute_batch(
        "INSERT INTO history (workspace, at, name, method, url, source, request, report)
         VALUES ('w', 1, 'Đơn hàng', 'GET', 'https://a.test', 'send', '{}', '{}');
         PRAGMA user_version = 1;",
    )
    .unwrap();
    drop(old);
    let db = Db::open(&path).unwrap();
    let filter = HistoryFilter {
        text: Some("don hang".into()),
        ..HistoryFilter::default()
    };
    assert_eq!(ids(&db, filter), [1]);
}

#[test]
fn searching_a_long_history_reads_only_the_index() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("s1post.db");
    let db = Db::open(&path).unwrap();
    db.add_history("w", &sent("https://a.test")).unwrap();
    let raw = Connection::open(&path).unwrap();
    let plan: String = raw
        .query_row(
            "EXPLAIN QUERY PLAN SELECT id FROM history WHERE removed_at IS NULL AND workspace = 'w'
             AND status < 400 AND instr(folded, 'x') ORDER BY id DESC LIMIT 200",
            [],
            |row| row.get(3),
        )
        .unwrap();
    assert!(plan.contains("COVERING INDEX history_by_filter"), "{plan}");
}

#[test]
fn sent_addresses_are_counted_once_each() {
    let db = Db::in_memory().unwrap();
    for (at, url, item) in [
        (1, "https://a.test/Orders?q=S%C3%A1ch", Some("x")),
        (3, "https://a.test/Orders?q=S%C3%A1ch", Some("x")),
        (2, "https://a.test/Orders?q=S%C3%A1ch", None),
        (4, "https://a.test/users", None),
    ] {
        let new = NewHistory {
            at,
            item: item.map(str::to_owned),
            ..sent(url)
        };
        db.add_history("w", &new).unwrap();
    }
    db.add_history("khac", &sent("https://a.test/orders"))
        .unwrap();
    let found = db.sent_addresses("w", "orders?q=sach", 9).unwrap();
    let brief = |address: &SentAddress| (address.item.clone(), address.at, address.times);
    assert_eq!(brief(&found[0]), (Some("x".into()), 3, 2));
    assert_eq!(brief(&found[1]), (None, 2, 1));
    assert_eq!(found.len(), 2);
    assert_eq!(db.sent_addresses("w", "a.test", 1).unwrap()[0].at, 4);
    // The request name is not an address.
    assert!(db.sent_addresses("w", "khach", 9).unwrap().is_empty());
    // An old address matching the start of the host name is not pushed out by newer rows.
    let id = db.add_history("w", &sent("https://orders.test/1")).unwrap();
    let first = |db: &Db| db.sent_addresses("w", "orders", 1).unwrap()[0].url.clone();
    assert_eq!(first(&db), "https://orders.test/1");
    db.remove_history("w", &[id]).unwrap();
    assert_eq!(first(&db), "https://a.test/Orders?q=S%C3%A1ch");
}
