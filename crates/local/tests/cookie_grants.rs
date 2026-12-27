use s1post_local::Db;

#[test]
fn a_script_reads_only_the_hosts_it_was_allowed_for() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::open(&dir.path().join("a.db")).unwrap();
    let allows = |host: &str, script: &str| db.allows_cookies("w", "shop", host, script).unwrap();
    let scripts = |list: &[&str]| list.iter().map(|one| one.to_string()).collect::<Vec<_>>();
    db.grant_cookies("w", "shop", "Shop", "bank.vn", &scripts(&["cũ"]))
        .unwrap();
    // Script mới có sau đó được đồng ý cho máy khác thì vẫn không đọc được máy trước.
    db.grant_cookies("w", "shop", "Shop", "ship.vn", &scripts(&["cũ", "mới"]))
        .unwrap();
    assert!(allows("bank.vn", "cũ") && allows("ship.vn", "mới"));
    assert!(!allows("bank.vn", "mới"));

    let edit = |old, new| db.learn_cookie_script("w", "shop", old, new).unwrap();
    edit(Some("mới"), "mới sửa");
    assert!(allows("ship.vn", "mới sửa") && !allows("bank.vn", "mới sửa"));
    edit(Some("lạ"), "lạ sửa");
    assert!(!db.knows_cookie_script("w", "shop", "lạ sửa").unwrap());
    edit(None, "vừa thêm");
    assert!(allows("ship.vn", "vừa thêm") && allows("bank.vn", "vừa thêm"));

    db.revoke_cookies("w", "shop", "ship.vn").unwrap();
    assert!(!allows("ship.vn", "cũ") && allows("bank.vn", "cũ"));
    db.revoke_cookies("w", "shop", "bank.vn").unwrap();
    assert!(!db.knows_cookie_script("w", "shop", "cũ").unwrap());
}
