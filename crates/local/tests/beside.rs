//! App, lệnh ở terminal và tiến trình nền cùng mở một cơ sở dữ liệu.

use std::{sync::Barrier, thread};

use s1post_local::{DATABASE, Db, FileKey};

#[test]
fn everyone_who_opens_new_data_at_once_gets_in() {
    for _ in 0..20 {
        let dir = tempfile::tempdir().unwrap();
        let together = Barrier::new(8);
        let opened: Vec<Result<(), String>> = thread::scope(|scope| {
            let opening: Vec<_> = (0..8)
                .map(|_| {
                    scope.spawn(|| {
                        together.wait();
                        let key = FileKey(dir.path().join("key"));
                        Db::open_beside(&dir.path().join(DATABASE), std::sync::Arc::new(key))
                            .map(drop)
                            .map_err(|error| error.to_string())
                    })
                })
                .collect();
            opening.into_iter().map(|one| one.join().unwrap()).collect()
        });
        assert!(opened.iter().all(Result::is_ok), "{opened:?}");
    }
}

/// Chỉ mở thôi thì không ghi gì, nếu không mỗi lượt của tiến trình nền làm mọi cửa sổ đọc lại dữ liệu.
#[test]
fn opening_data_that_is_up_to_date_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let open = || {
        let key = FileKey(dir.path().join("key"));
        Db::open_beside(&dir.path().join(DATABASE), std::sync::Arc::new(key)).unwrap()
    };
    let app = open();
    let before = app.data_version().unwrap();
    drop(open());
    assert_eq!(app.data_version().unwrap(), before);
}
