use std::{sync::Arc, thread};

use s1post_local::{Db, DbError, EnvFile, FileKey, Key, KeySource, SecretInfo};
use serde_json::json;

#[test]
fn data_survives_closing_the_app() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("s1post.db");
    let db = Db::open(&path).unwrap();
    db.set_state("", "theme", Some(&json!("dark"))).unwrap();
    db.remember_workspace("w", "w", "/a", "A").unwrap();
    drop(db);
    let db = Db::open(&path).unwrap();
    assert_eq!(db.state("", "theme").unwrap(), Some(json!("dark")));
    assert_eq!(db.workspaces().unwrap()[0].name, "A");
    db.set_state("", "theme", None).unwrap();
    assert_eq!(db.state("", "theme").unwrap(), None);
}

#[test]
fn state_of_one_workspace_is_not_seen_in_another() {
    let db = Db::in_memory().unwrap();
    db.set_state("a", "tab", Some(&json!(1))).unwrap();
    db.set_state("b", "tab", Some(&json!(2))).unwrap();
    assert_eq!(db.states("a").unwrap()["tab"], json!(1));
    assert_eq!(db.state("", "tab").unwrap(), None);
}

#[test]
fn local_value_can_say_the_variable_is_gone() {
    let db = Db::in_memory().unwrap();
    db.set_local_value("w", "e", "token", Some(&json!({ "a": 1 })))
        .unwrap();
    db.set_local_value("w", "e", "cu", None).unwrap();
    let values = db.local_values("w", "e").unwrap();
    assert_eq!(values["token"], Some(json!({ "a": 1 })));
    assert_eq!(values["cu"], None);
    assert_eq!(db.local_value("w", "e", "cu").unwrap(), Some(None));
    assert_eq!(db.local_value("w", "e", "lạ").unwrap(), None);
    assert_eq!(
        db.local_value("w", "e", "token").unwrap(),
        Some(Some(json!({ "a": 1 })))
    );
    db.forget_local_value("w", "e", "cu").unwrap();
    assert!(!db.local_values("w", "e").unwrap().contains_key("cu"));
}

#[test]
fn secrets_are_unreadable_without_the_key() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("s1post.db");
    let db = Db::open(&path).unwrap();
    let key = Key::random().unwrap();
    let info = SecretInfo {
        domains: vec!["a.test".into()],
        ..SecretInfo::default()
    };
    db.put_secret(&key, "vault", "token", "gia-tri-rat-bi-mat", &info)
        .unwrap();
    assert_eq!(
        db.secret(&key, "vault", "token").unwrap().as_deref(),
        Some("gia-tri-rat-bi-mat")
    );
    assert_eq!(db.secrets("vault").unwrap()[0].info, info);
    assert!(db.has_secret("vault", "token").unwrap());
    assert!(!db.has_secret("vault", "lạ").unwrap());
    let other = Key::random().unwrap();
    assert!(matches!(
        db.secret(&other, "vault", "token"),
        Err(DbError::Unsealable)
    ));
    drop(db);
    let written: Vec<u8> = std::fs::read_dir(dir.path())
        .unwrap()
        .flat_map(|entry| std::fs::read(entry.unwrap().path()).unwrap())
        .collect();
    let needle = b"gia-tri-rat-bi-mat";
    assert!(!written.windows(needle.len()).any(|part| part == needle));
}

#[test]
fn file_key_is_created_once_and_private() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let source = FileKey(dir.path().join("khoa"));
    let first = source.key().unwrap();
    assert_eq!(source.key().unwrap().bytes(), first.bytes());
    let mode = std::fs::metadata(&source.0).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    std::fs::write(&source.0, "ngắn").unwrap();
    assert!(source.key().is_err());
}

#[test]
fn data_from_a_newer_app_is_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("s1post.db");
    drop(Db::open(&path).unwrap());
    let raw = rusqlite::Connection::open(&path).unwrap();
    raw.pragma_update(None, "user_version", 99).unwrap();
    drop(raw);
    assert!(matches!(Db::open(&path), Err(DbError::Newer)));
}

#[test]
fn a_dotenv_file_is_remembered_for_each_environment() {
    let db = Db::in_memory().unwrap();
    let file = |environment: &str, stamp: &str| EnvFile {
        environment: environment.into(),
        path: "/dự án/.env".into(),
        stamp: stamp.into(),
    };
    db.save_env_file("w", &file("a", "1")).unwrap();
    db.save_env_file("w", &file("a", "2")).unwrap();
    db.save_env_file("w", &file("b", "1")).unwrap();
    db.save_env_file("khác", &file("a", "1")).unwrap();
    assert_eq!(db.env_files("w").unwrap(), [file("a", "2"), file("b", "1")]);
    db.forget_env_file("w", "a").unwrap();
    assert_eq!(db.env_files("w").unwrap(), [file("b", "1")]);
}

#[test]
fn data_of_an_older_app_is_kept_when_tables_are_added() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("s1post.db");
    let raw = rusqlite::Connection::open(&path).unwrap();
    raw.execute_batch(include_str!("../src/schema/1.sql"))
        .unwrap();
    raw.pragma_update(None, "user_version", 1).unwrap();
    raw.execute("INSERT INTO state VALUES ('', 'theme', '\"dark\"')", [])
        .unwrap();
    drop(raw);
    let db = Db::open(&path).unwrap();
    assert_eq!(db.state("", "theme").unwrap(), Some(json!("dark")));
    assert!(db.env_files("w").unwrap().is_empty());
}

#[test]
fn many_programs_opening_a_new_store_agree_on_one_key_and_never_find_it_busy() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("s1post.db");
    let write = |at: usize| {
        let key = Arc::new(FileKey(dir.path().join("key")));
        let db = Db::open_beside(&path, key).unwrap();
        for turn in 0..10 {
            let name = format!("b{at}-{turn}");
            db.put_secret(db.key().unwrap(), "w", &name, &name, &SecretInfo::default())
                .unwrap();
        }
    };
    thread::scope(|all| {
        for at in 0..8 {
            all.spawn(move || write(at));
        }
    });
    let db = Db::open(&path).unwrap();
    for at in 0..8 {
        let name = format!("b{at}-9");
        let kept = db.secret(db.key().unwrap(), "w", &name).unwrap();
        assert_eq!(kept, Some(name));
    }
}
