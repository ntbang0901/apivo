//! Vault values that the scanner compares against.

use s1post_local::{Db, NewVaultItem, NewVaultStore, VaultLink};
use s1post_shared::scan::{has_vault_values, vault_values};

#[test]
fn an_item_read_from_an_external_store_does_not_ask_for_the_vault_key() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::open(&dir.path().join("a.db")).unwrap();
    let key = db.vault_key().unwrap().unwrap();
    let store = db
        .add_vault_store(&NewVaultStore {
            name: "Vault".into(),
            kind: "hashiCorp".into(),
            config: "{}".into(),
        })
        .unwrap();
    let place = "kv2:secret:app/prod#password".into();
    let linked = NewVaultItem {
        name: "from a store".into(),
        enabled: true,
        link: Some(VaultLink { store, place }),
        ..NewVaultItem::default()
    };
    db.add_vault_item(&key, &linked).unwrap();
    assert!(!has_vault_values(&db).unwrap());

    let kept = NewVaultItem {
        name: "typed".into(),
        value: Some("abc-123".into()),
        enabled: true,
        ..NewVaultItem::default()
    };
    db.add_vault_item(&key, &kept).unwrap();
    assert!(has_vault_values(&db).unwrap());
    assert_eq!(vault_values(&db, &key).unwrap(), ["abc-123"]);
}
