use apivo_local::{BackupPull, Db, Key, RemoteRow};

#[test]
fn a_copy_that_ends_late_says_nothing_about_what_was_set_meanwhile() {
    let db = Db::in_memory().unwrap();
    let key = Key::random().unwrap();
    db.save_remote(&RemoteRow {
        id: "r".into(),
        address: "https://team.test/".into(),
        pin: None,
        name: "team.test".into(),
    })
    .unwrap();
    let old = BackupPull {
        remote: "r".into(),
        folder: "/old".into(),
        keep: 7,
        key_id: "k".into(),
        files: vec![],
        tried_at: None,
        done_at: None,
        error: None,
        stopped: false,
    };
    db.start_backup_pull(&key, &old, "token").unwrap();
    let new = BackupPull {
        folder: "/new".into(),
        ..old.clone()
    };
    db.change_backup_pull(&new).unwrap();
    let done = |pull: &BackupPull| BackupPull {
        files: vec!["one".into()],
        tried_at: Some(1),
        done_at: Some(1),
        ..pull.clone()
    };
    db.record_backup_pull(&done(&old)).unwrap();
    assert_eq!(db.backup_pull("r").unwrap().unwrap(), new);
    db.record_backup_pull(&done(&new)).unwrap();
    assert_eq!(db.backup_pull("r").unwrap().unwrap(), done(&new));

    // Nor does a try that was under way when signing out put its own reason over that one.
    let signed_out = BackupPull {
        error: Some("signed out".into()),
        stopped: true,
        ..done(&new)
    };
    db.record_backup_pull(&signed_out).unwrap();
    let refused = BackupPull {
        error: Some("the key is gone".into()),
        ..signed_out.clone()
    };
    db.record_backup_pull(&refused).unwrap();
    assert_eq!(db.backup_pull("r").unwrap().unwrap(), signed_out);
}
