//! The command already runs this version while the earlier one is still open, as after an update on
//! Linux that waits for a restart.
#![cfg(unix)]

mod support;

use std::fs::{self, File};

use apivo_local::{Db, home};
use support::Place;

#[test]
fn a_schedule_leaves_the_data_to_the_open_app_and_a_command_says_what_to_do() {
    let place = Place::new();
    let base = match cfg!(target_os = "macos") {
        true => place.path("Library/Application Support"),
        false => place.path(".local/share"),
    };
    let old = home::earlier(&base, cfg!(debug_assertions));
    fs::create_dir_all(&old).unwrap();
    drop(Db::open(&old.join("s1post.db")).unwrap());
    let app = File::create(old.join("monitor.lock")).unwrap();
    app.try_lock().unwrap();
    let moved = home::usual(&base, cfg!(debug_assertions)).join("apivo.db");

    let tick = place.apivo(&["monitor", "tick"]).exits(0);
    assert_eq!((tick.out.as_str(), tick.err.as_str()), ("", ""));
    let list = place.apivo(&["workspace", "list"]);
    assert_ne!(list.code, 0, "{list:?}");
    assert!(list.err.contains("Quit it"), "{list:?}");
    assert!(!moved.exists());

    drop(app);
    place.apivo(&["workspace", "list"]).exits(0);
    assert!(moved.exists());
}
