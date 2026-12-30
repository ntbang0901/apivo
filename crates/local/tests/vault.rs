use std::{path::Path, sync::Arc};

use apivo_local::{
    Db, DbError, Key, NewVaultItem, NewVaultStore, StoreSecret, VaultChange, VaultLink,
    new_recovery_code, open_with, seal_with,
};
use serde_json::json;

fn item(name: &str, value: &str) -> NewVaultItem {
    NewVaultItem {
        name: name.into(),
        value: Some(value.into()),
        enabled: true,
        ..NewVaultItem::default()
    }
}

/// Every byte in the data directory, SQLite's write-ahead log included.
fn on_disk(dir: &Path) -> Vec<u8> {
    std::fs::read_dir(dir)
        .unwrap()
        .flat_map(|entry| std::fs::read(entry.unwrap().path()).unwrap())
        .collect()
}

fn holds(bytes: &[u8], text: &str) -> bool {
    bytes
        .windows(text.len())
        .any(|part| part == text.as_bytes())
}

#[test]
fn opening_beside_a_running_app_keeps_what_it_can_still_undo() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.db");
    let app = Db::open(&path).unwrap();
    let key = app.vault_key().unwrap().unwrap();
    let id = app.add_vault_item(&key, &item("khóa", "x")).unwrap();
    app.remove_vault_items(std::slice::from_ref(&id)).unwrap();

    let beside = Arc::new(apivo_local::FileKey(dir.path().join("key")));
    let beside = Db::open_beside(&path, beside).unwrap();
    assert!(beside.vault_items().unwrap().is_empty());
    app.restore_vault_items(&[id]).unwrap();
    assert_eq!(beside.vault_items().unwrap().len(), 1);
}

#[test]
fn an_item_keeps_its_value_when_it_is_renamed() {
    let db = Db::in_memory().unwrap();
    let key = db.vault_key().unwrap().unwrap();
    let id = db
        .add_vault_item(&key, &item("khóa 🔑", "giá trị\nhai dòng"))
        .unwrap();
    let change = VaultChange {
        name: Some("tên mới".into()),
        domains: Some(vec!["*.vi-du.vn".into()]),
        ..VaultChange::default()
    };
    db.change_vault_item(&id, &change).unwrap();
    assert!(db.vault_item("khóa 🔑").unwrap().is_none());
    let found = db.vault_item("tên mới").unwrap().unwrap();
    assert_eq!(found.domains, ["*.vi-du.vn"]);
    assert!(found.enabled && found.has_value);
    let value = db.vault_value(&key, &id).unwrap();
    assert_eq!(value.as_deref(), Some("giá trị\nhai dòng"));
}

#[test]
fn two_items_cannot_share_a_name() {
    let db = Db::in_memory().unwrap();
    let key = db.vault_key().unwrap().unwrap();
    let first = db.add_vault_item(&key, &item("token", "một")).unwrap();
    let taken = |result| matches!(result, Err(DbError::NameTaken(name)) if name == "token");
    assert!(taken(
        db.add_vault_item(&key, &item("token", "hai")).map(drop)
    ));
    let other = db.add_vault_item(&key, &item("khác", "ba")).unwrap();
    let rename = VaultChange {
        name: Some("token".into()),
        ..VaultChange::default()
    };
    assert!(taken(db.change_vault_item(&other, &rename)));
    db.remove_vault_items(std::slice::from_ref(&first)).unwrap();
    db.change_vault_item(&other, &rename).unwrap();
    // The name has a new owner, so the old item cannot come back over it.
    assert!(taken(db.restore_vault_items(&[first])));
}

#[test]
fn a_removed_item_can_come_back_until_the_app_closes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("apivo.db");
    let db = Db::open(&path).unwrap();
    let key = db.vault_key().unwrap().unwrap();
    let id = db.add_vault_item(&key, &item("a", "1")).unwrap();
    db.remove_vault_items(std::slice::from_ref(&id)).unwrap();
    assert!(db.vault_items().unwrap().is_empty());
    db.restore_vault_items(std::slice::from_ref(&id)).unwrap();
    assert_eq!(db.vault_items().unwrap().len(), 1);
    db.remove_vault_items(std::slice::from_ref(&id)).unwrap();
    drop(db);
    let db = Db::open(&path).unwrap();
    let too_late = db.restore_vault_items(&[id]);
    assert!(matches!(too_late, Err(DbError::NoVaultItem)));
    assert!(db.vault_items().unwrap().is_empty());
}

#[test]
fn a_password_replaces_the_automatic_opening() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("apivo.db");
    let db = Db::open(&path).unwrap();
    let key = db.vault_key().unwrap().unwrap();
    let id = db
        .add_vault_item(&key, &item("a", "bí-mật-của-két"))
        .unwrap();
    let code = new_recovery_code().unwrap();
    db.set_vault_password(&key, "Mật khẩu số 1", Some(&code))
        .unwrap();
    drop(db);

    let db = Db::open(&path).unwrap();
    assert!(db.vault_key().unwrap().is_none());
    assert!(db.unlock_vault("sai").unwrap().is_none());
    // The same letters with combining marks, as another keyboard types them.
    let key = db
        .unlock_vault("Mâ\u{323}t khâ\u{309}u sô\u{301} 1")
        .unwrap()
        .unwrap();
    assert_eq!(
        db.vault_value(&key, &id).unwrap().as_deref(),
        Some("bí-mật-của-két")
    );
    let typed = code.replace('-', " ").to_lowercase();
    assert!(db.unlock_vault_with_code(&typed).unwrap().is_some());

    db.set_vault_password(&key, "mật khẩu số 2", None).unwrap();
    assert!(db.unlock_vault("Mật khẩu số 1").unwrap().is_none());
    assert!(db.unlock_vault("mật khẩu số 2").unwrap().is_some());
    assert!(db.unlock_vault_with_code(&code).unwrap().is_some());

    db.clear_vault_password(&key).unwrap();
    assert!(db.unlock_vault("mật khẩu số 2").unwrap().is_none());
    let key = db.vault_key().unwrap().unwrap();
    assert!(db.vault_value(&key, &id).unwrap().is_some());
    drop(db);
    assert!(!holds(&on_disk(dir.path()), "bí-mật-của-két"));
}

#[test]
fn changing_the_password_does_not_touch_the_items() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("apivo.db");
    let db = Db::open(&path).unwrap();
    let key = db.vault_key().unwrap().unwrap();
    db.add_vault_item(&key, &item("a", "1")).unwrap();
    let sealed = || -> Vec<u8> {
        rusqlite::Connection::open(&path)
            .unwrap()
            .query_row("SELECT sealed FROM vault_item", [], |row| row.get(0))
            .unwrap()
    };
    let before = sealed();
    db.set_vault_password(&key, "một", None).unwrap();
    db.set_vault_password(&key, "hai", None).unwrap();
    assert_eq!(sealed(), before);
}

#[test]
fn resetting_keeps_names_and_drops_values() {
    let db = Db::in_memory().unwrap();
    let key = db.vault_key().unwrap().unwrap();
    let id = db.add_vault_item(&key, &item("a", "1")).unwrap();
    db.set_vault_password(&key, "quên mất", None).unwrap();
    db.reset_vault().unwrap();
    let left = db.vault_items().unwrap();
    assert_eq!((left[0].name.as_str(), left[0].has_value), ("a", false));
    let key = db.vault_key().unwrap().unwrap();
    assert_eq!(db.vault_value(&key, &id).unwrap(), None);
    db.set_vault_value(&key, &id, Some("mới")).unwrap();
    assert_eq!(db.vault_value(&key, &id).unwrap().as_deref(), Some("mới"));
}

#[test]
fn a_changed_app_key_is_reported_and_can_be_reset() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("apivo.db");
    let db = Db::open(&path).unwrap();
    db.vault_key().unwrap();
    drop(db);
    let db = Db::open_with(&path, Arc::new(Key::random().unwrap())).unwrap();
    assert!(matches!(db.vault_key(), Err(DbError::Unsealable)));
    db.reset_vault().unwrap();
    assert!(db.vault_key().unwrap().is_some());
}

#[test]
fn a_grant_covers_only_the_scripts_that_were_seen() {
    let db = Db::in_memory().unwrap();
    db.grant_vault("w", "c", "Khách hàng", &["pm.vault.get('a')".into()])
        .unwrap();
    let allows = |script: &str| db.allows_vault_script("w", "c", script).unwrap();
    assert!(allows("pm.vault.get('a')"));
    assert!(!allows("pm.vault.get('a');"));
    assert!(
        !db.allows_vault_script("khác", "c", "pm.vault.get('a')")
            .unwrap()
    );
    db.learn_vault_script("w", "c", "mới").unwrap();
    assert!(allows("mới"));
    assert_eq!(db.vault_grants().unwrap()[0].name, "Khách hàng");
    db.revoke_vault("w", "c").unwrap();
    assert!(!allows("mới") && !db.has_vault_grant("w", "c").unwrap());
}

#[test]
fn erasing_a_workspace_forgets_its_grants() {
    let db = Db::in_memory().unwrap();
    db.remember_workspace("w", "w", "/a", "A").unwrap();
    db.grant_vault("w", "c", "C", &["x".into()]).unwrap();
    db.erase_workspace("w").unwrap();
    assert!(db.vault_grants().unwrap().is_empty());
    assert!(!db.allows_vault_script("w", "c", "x").unwrap());
}

#[test]
fn text_sealed_with_a_password_opens_on_another_machine() {
    let sealed = seal_with("mật khẩu dài", "nơi", "nội dung").unwrap();
    assert!(!sealed.to_string().contains("nội dung"));
    assert_eq!(
        open_with("mật khẩu dài", "nơi", &sealed).unwrap(),
        "nội dung"
    );
    assert!(matches!(
        open_with("sai", "nơi", &sealed),
        Err(DbError::Unsealable)
    ));
    for (field, bad) in [
        ("n", json!(1u64 << 40)),
        ("n", json!(3)),
        ("data", json!("@")),
    ] {
        let mut sealed = sealed.clone();
        sealed[field] = bad;
        assert!(open_with("mật khẩu dài", "nơi", &sealed).is_err());
    }
}

#[test]
fn local_values_of_an_older_app_are_sealed_on_the_first_opening() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("apivo.db");
    drop(Db::open(&path).unwrap());
    let raw = rusqlite::Connection::open(&path).unwrap();
    raw.execute(
        "INSERT INTO local_value (workspace, scope, name, value)
         VALUES ('w', 'e', 'token', '\"chữ-thường-cũ\"'), ('w', 'e', 'gone', NULL)",
        [],
    )
    .unwrap();
    drop(raw);
    assert!(holds(&on_disk(dir.path()), "chữ-thường-cũ"));
    let db = Db::open(&path).unwrap();
    // The write-ahead log must be clean too, while the app is still running.
    assert!(!holds(&on_disk(dir.path()), "chữ-thường-cũ"));
    let values = db.local_values("w", "e").unwrap();
    assert_eq!(values["token"], Some(json!("chữ-thường-cũ")));
    assert_eq!(values["gone"], None);
    db.set_local_value("w", "e", "token", Some(&json!("giá-trị-mới")))
        .unwrap();
    assert_eq!(
        db.local_value("w", "e", "token").unwrap(),
        Some(Some(json!("giá-trị-mới")))
    );
    drop(db);
    assert!(!holds(&on_disk(dir.path()), "giá-trị-mới"));
}

fn linked(name: &str, store: &str, place: &str) -> NewVaultItem {
    NewVaultItem {
        name: name.into(),
        enabled: true,
        link: Some(VaultLink {
            store: store.into(),
            place: place.into(),
        }),
        ..NewVaultItem::default()
    }
}

fn store(db: &Db, name: &str) -> String {
    let new = NewVaultStore {
        name: name.into(),
        kind: "hashiCorp".into(),
        config: r#"{"address":"https://kho.vi-du.vn"}"#.into(),
    };
    db.add_vault_store(&new).unwrap()
}

#[test]
fn a_linked_item_holds_no_value_and_scripts_cannot_write_it() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::open(&dir.path().join("a.db")).unwrap();
    let key = db.vault_key().unwrap().unwrap();
    let id = db
        .add_vault_item(&key, &item("khóa", "gia-tri-se-bi-xoa"))
        .unwrap();
    let kho = store(&db, "Kho công ty");
    let link = VaultLink {
        store: kho.clone(),
        place: "secret/app#password".into(),
    };
    db.set_vault_link(&id, &link).unwrap();

    let found = db.vault_item("khóa").unwrap().unwrap();
    assert!(found.has_value);
    assert_eq!(found.link, Some(link));
    assert_eq!(db.vault_value(&key, &id).unwrap(), None);
    assert!(matches!(
        db.put_vault_value(&key, "khóa", "x"),
        Err(DbError::Linked(name)) if name == "khóa"
    ));

    // Typing a value stops reading from the store.
    db.set_vault_value(&key, &id, Some("gõ tay")).unwrap();
    assert_eq!(db.vault_item("khóa").unwrap().unwrap().link, None);
    assert_eq!(
        db.vault_value(&key, &id).unwrap().as_deref(),
        Some("gõ tay")
    );
}

#[test]
fn a_store_keeps_its_secrets_sealed_and_can_come_back_after_removal() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::open(&dir.path().join("a.db")).unwrap();
    let key = db.vault_key().unwrap().unwrap();
    let id = store(&db, "Kho công ty");
    db.set_store_secret(&key, &id, StoreSecret::Credentials, Some("khoa-dang-nhap"))
        .unwrap();
    db.set_store_secret(&key, &id, StoreSecret::Session, Some("phien-dang-nhap"))
        .unwrap();
    assert!(db.vault_store(&id).unwrap().unwrap().has_credentials);
    let bytes = on_disk(dir.path());
    assert!(!holds(&bytes, "khoa-dang-nhap") && !holds(&bytes, "phien-dang-nhap"));
    let read = |which| db.store_secret(&key, &id, which).unwrap();
    assert_eq!(
        read(StoreSecret::Credentials).as_deref(),
        Some("khoa-dang-nhap")
    );
    assert_eq!(
        read(StoreSecret::Session).as_deref(),
        Some("phien-dang-nhap")
    );

    db.remove_vault_store(&id).unwrap();
    assert!(db.vault_stores().unwrap().is_empty());
    let other = store(&db, "Kho công ty");
    assert!(matches!(
        db.restore_vault_store(&id),
        Err(DbError::StoreNameTaken(_))
    ));
    db.remove_vault_store(&other).unwrap();
    db.restore_vault_store(&id).unwrap();
    assert_eq!(db.vault_stores().unwrap().len(), 1);

    db.reset_vault().unwrap();
    let kept = db.vault_store(&id).unwrap().unwrap();
    assert!(!kept.has_credentials);
    assert_eq!(kept.name, "Kho công ty");
}

#[test]
fn links_added_together_are_all_or_nothing() {
    let db = Db::in_memory().unwrap();
    let kho = store(&db, "Kho");
    let new = [linked("một", &kho, "a#b"), linked("một", &kho, "a#c")];
    assert!(matches!(
        db.add_vault_links(&new),
        Err(DbError::NameTaken(_))
    ));
    assert!(db.vault_items().unwrap().is_empty());
}

#[test]
fn items_saved_before_external_stores_are_all_still_there() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.db");
    let id = {
        let db = Db::open(&path).unwrap();
        let key = db.vault_key().unwrap().unwrap();
        db.add_vault_item(&key, &item("cũ", "giá trị cũ")).unwrap()
    };
    // Take the database back to the version without external stores.
    let raw = rusqlite::Connection::open(&path).unwrap();
    // Tables of later versions must go too, since reopening runs those steps again.
    raw.execute_batch(
        "DROP TABLE agent_message;
         DROP TABLE agent_chat;
         DROP TABLE agent_step;
         DROP TABLE agent_turn;
         DROP TABLE agent_script;
         DROP TABLE agent_reach;
         DROP TABLE agent_connection;
         DROP TABLE vault_store;
         ALTER TABLE vault_item DROP COLUMN store;
         ALTER TABLE vault_item DROP COLUMN place;
         DROP TABLE backup_pull;
         DROP TABLE remote_session;
         DROP TABLE remote;
         DROP TABLE sync_base;
         DROP TABLE sync_link;
         DROP TABLE sync_applying;
         DROP TABLE sync_held;
         DROP TABLE sync_outbox;
         DROP TABLE sync_question;
         DROP TABLE sync_refused;
         DROP TABLE sync_log;
         PRAGMA user_version = 15;",
    )
    .unwrap();
    drop(raw);

    let db = Db::open(&path).unwrap();
    let key = db.vault_key().unwrap().unwrap();
    let kept = db.vault_item("cũ").unwrap().unwrap();
    assert_eq!((kept.id.as_str(), kept.link), (id.as_str(), None));
    assert_eq!(
        db.vault_value(&key, &id).unwrap().as_deref(),
        Some("giá trị cũ")
    );
}
