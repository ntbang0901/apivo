use s1post_local::{Db, Key};
use serde_json::json;

fn active(db: &Db, workspace: &str, config: &str) -> Option<String> {
    let row = db.active_token(workspace, config).unwrap();
    row.map(|row| row.id)
}

#[test]
fn one_token_is_in_use_for_each_way_of_getting_it() {
    let db = Db::in_memory().unwrap();
    let key = Key::random().unwrap();
    for (workspace, id, config) in [
        ("w", "1", "a"),
        ("w", "2", "a"),
        ("w", "3", "b"),
        ("v", "4", "a"),
    ] {
        let info = json!({ "name": format!("Mã {id} 🔑") });
        db.put_token(
            &key,
            workspace,
            (id, config),
            &info,
            &format!("bi-mat-{id}"),
        )
        .unwrap();
    }
    assert_eq!(active(&db, "w", "a").as_deref(), Some("2"));
    assert_eq!(active(&db, "w", "b").as_deref(), Some("3"));
    db.use_token("w", "1").unwrap();
    assert_eq!(active(&db, "w", "a").as_deref(), Some("1"));
    assert_eq!(active(&db, "v", "a").as_deref(), Some("4"));
    // An ID of another workspace is out of reach.
    db.use_token("w", "4").unwrap();
    db.remove_token("w", "4").unwrap();
    assert_eq!(active(&db, "w", "a").as_deref(), Some("1"));
    assert!(db.token("v", "4").unwrap().is_some());

    db.remove_token("w", "1").unwrap();
    assert_eq!(active(&db, "w", "a").as_deref(), Some("2"));
    assert_eq!(db.token_value(&key, "w", "1").unwrap(), None);
    assert_eq!(
        db.token_value(&key, "w", "2").unwrap().as_deref(),
        Some("bi-mat-2")
    );
    let names: Vec<_> = db
        .tokens("w")
        .unwrap()
        .into_iter()
        .map(|row| row.info["name"].clone())
        .collect();
    assert_eq!(names, ["Mã 3 🔑", "Mã 2 🔑"]);
}

#[test]
fn renewing_a_token_leaves_the_choice_alone_and_never_brings_one_back() {
    let db = Db::in_memory().unwrap();
    let key = Key::random().unwrap();
    for id in ["1", "2"] {
        db.put_token(&key, "w", (id, "a"), &json!({}), "cũ")
            .unwrap();
    }
    let renew = |id: &str| db.renew_token(&key, "w", id, &json!({ "name": "mới" }), "mới");
    assert!(renew("1").unwrap());
    assert_eq!(active(&db, "w", "a").as_deref(), Some("2"));
    let value = |id: &str| db.token_value(&key, "w", id).unwrap();
    assert_eq!(
        (value("1").as_deref(), value("2").as_deref()),
        (Some("mới"), Some("cũ"))
    );
    db.remove_token("w", "1").unwrap();
    assert!(!renew("1").unwrap());
    assert_eq!(value("1"), None);
    assert_eq!(db.tokens("w").unwrap().len(), 1);
}

#[test]
fn erasing_a_workspace_takes_its_tokens_along() {
    let db = Db::in_memory().unwrap();
    let key = Key::random().unwrap();
    for workspace in ["w", "wx"] {
        db.put_token(
            &key,
            workspace,
            (&format!("t-{workspace}"), "a"),
            &json!({}),
            "x",
        )
        .unwrap();
    }
    db.erase_workspace("w").unwrap();
    assert!(db.tokens("w").unwrap().is_empty());
    assert_eq!(db.token_value(&key, "w", "t-w").unwrap(), None);
    assert_eq!(
        db.token_value(&key, "wx", "t-wx").unwrap().as_deref(),
        Some("x")
    );
}
