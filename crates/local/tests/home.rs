//! A machine that ran the app under its earlier name keeps all its data under the new one.

use std::{fs, path::Path, sync::Arc};

use apivo_local::{Db, FileKey, home};
use serde_json::json;

/// What the earlier version left behind: its database, key and files under its own folder.
fn earlier_data(base: &Path) {
    let old = base.join("dev.s1post.desktop");
    let scratch = old.join("scratch/w1");
    for folder in [
        "logs",
        "templates",
        "trash/w1",
        "bin",
        "dev",
        "monitor-running",
    ] {
        fs::create_dir_all(old.join(folder)).unwrap();
    }
    fs::create_dir_all(&scratch).unwrap();
    fs::write(old.join("key"), [7; 32]).unwrap();
    fs::write(old.join("key.lock"), "").unwrap();
    fs::write(old.join("monitor.lock"), "").unwrap();
    fs::write(old.join("templates/a.json"), "mẫu 📦").unwrap();
    fs::write(old.join("trash/w1/gone.yaml"), "name: gone\n").unwrap();
    fs::write(scratch.join("s1post.yaml"), "s1post: 1\nid: w1\n").unwrap();
    fs::write(old.join(".window-state.json"), "{}").unwrap();
    fs::write(old.join("bin/s1post"), "link").unwrap();
    fs::write(old.join("dev/s1post.db"), "data of a development build").unwrap();

    let db = Db::open(&old.join("s1post.db")).unwrap();
    let inside = scratch.display().to_string();
    db.remember_workspace("w1", "w1", &inside, "Scratch")
        .unwrap();
    db.remember_workspace("w2", "w2", "/home/a/api", "Cửa hàng 🚀")
        .unwrap();
    db.set_state("", "theme", Some(&json!("dark"))).unwrap();
    db.set_state("w1", "file", Some(&json!({ "path": inside })))
        .unwrap();
    let key = db.key().unwrap();
    db.put_secret(key, "w2", "token", "bí mật", &Default::default())
        .unwrap();
}

fn open(dir: &Path) -> Db {
    Db::open_with(&home::database_in(dir), Arc::new(FileKey(dir.join("key")))).unwrap()
}

#[test]
fn a_new_machine_starts_in_the_folder_of_the_current_name() {
    let base = tempfile::tempdir().unwrap();
    let dir = home::data_dir(Some(base.path()), None, false).unwrap();
    assert_eq!(dir, base.path().join("dev.apivo.desktop"));
    assert_eq!(home::database_in(&dir), dir.join("apivo.db"));
    let built = home::data_dir(Some(base.path()), None, true).unwrap();
    assert_eq!(built, base.path().join("dev.apivo.desktop/dev"));
}

#[test]
fn the_data_of_the_earlier_name_is_there_and_the_old_copy_is_kept() {
    let base = tempfile::tempdir().unwrap();
    earlier_data(base.path());
    let old = base.path().join("dev.s1post.desktop");

    let dir = home::data_dir(Some(base.path()), None, false).unwrap();

    assert_eq!(dir, base.path().join("dev.apivo.desktop"));
    assert_eq!(home::database_in(&dir), dir.join("apivo.db"));
    for kept in [
        "key",
        "templates/a.json",
        "trash/w1/gone.yaml",
        "scratch/w1/s1post.yaml",
        ".window-state.json",
    ] {
        assert_eq!(
            fs::read(dir.join(kept)).unwrap(),
            fs::read(old.join(kept)).unwrap(),
            "{kept}"
        );
    }
    for left in ["bin", "dev", "monitor-running", "monitor.lock", "s1post.db"] {
        assert!(!dir.join(left).exists(), "{left}");
    }
    let db = open(&dir);
    assert_eq!(db.state("", "theme").unwrap(), Some(json!("dark")));
    let key = db.key().unwrap();
    assert_eq!(
        db.secret(key, "w2", "token").unwrap().as_deref(),
        Some("bí mật")
    );
    // Paths into the old folder follow the files; paths elsewhere stay.
    let scratch = dir.join("scratch/w1").display().to_string();
    assert_eq!(db.workspace("w1").unwrap().unwrap().path, scratch);
    assert_eq!(db.workspace("w2").unwrap().unwrap().path, "/home/a/api");
    assert_eq!(
        db.state("w1", "file").unwrap(),
        Some(json!({ "path": scratch }))
    );
    let before = open(&old);
    let inside = old.join("scratch/w1").display().to_string();
    assert_eq!(before.workspace("w1").unwrap().unwrap().path, inside);
}

#[test]
fn a_move_cut_off_midway_is_done_again() {
    let base = tempfile::tempdir().unwrap();
    earlier_data(base.path());
    let new = base.path().join("dev.apivo.desktop");
    fs::create_dir_all(new.join("templates")).unwrap();
    fs::write(new.join("templates/a.json"), "half").unwrap();
    fs::write(new.join("apivo.db.part"), "half a database").unwrap();

    let dir = home::data_dir(Some(base.path()), None, false).unwrap();

    assert_eq!(
        fs::read_to_string(dir.join("templates/a.json")).unwrap(),
        "mẫu 📦"
    );
    assert!(!dir.join("apivo.db.part").exists());
    assert_eq!(open(&dir).workspaces().unwrap().len(), 2);
}

#[test]
fn once_moved_the_old_folder_is_not_read_again() {
    let base = tempfile::tempdir().unwrap();
    earlier_data(base.path());
    let dir = home::data_dir(Some(base.path()), None, false).unwrap();
    open(&dir)
        .set_state("", "theme", Some(&json!("light")))
        .unwrap();
    let old = base.path().join("dev.s1post.desktop");
    fs::write(old.join("templates/a.json"), "changed later").unwrap();

    home::data_dir(Some(base.path()), None, false).unwrap();

    assert_eq!(open(&dir).state("", "theme").unwrap(), Some(json!("light")));
    assert_eq!(
        fs::read_to_string(dir.join("templates/a.json")).unwrap(),
        "mẫu 📦"
    );
}

#[test]
fn a_move_that_fails_says_why_and_leaves_nothing_to_be_mistaken_for_the_data() {
    let base = tempfile::tempdir().unwrap();
    let old = base.path().join("dev.s1post.desktop");
    fs::create_dir_all(&old).unwrap();
    fs::write(old.join("s1post.db"), "this is not a database, it is text").unwrap();

    let error = home::data_dir(Some(base.path()), None, false).unwrap_err();

    let said = error.to_string();
    assert!(said.contains("dev.s1post.desktop"), "{said}");
    assert!(said.contains("Nothing was removed"), "{said}");
    assert!(!base.path().join("dev.apivo.desktop/apivo.db").exists());
}

#[test]
fn a_folder_the_user_named_is_used_as_it_is() {
    let base = tempfile::tempdir().unwrap();
    let own = base.path().join("own");
    fs::create_dir_all(&own).unwrap();
    fs::write(own.join("s1post.db"), "").unwrap();

    let dir = home::data_dir(Some(base.path()), Some(&own), false).unwrap();

    assert_eq!(dir, own);
    assert_eq!(home::database_in(&dir), own.join("s1post.db"));
}

/// A scheduler set up by the earlier version names its old folder in the environment.
#[test]
fn naming_the_old_usual_folder_means_the_usual_one() {
    let base = tempfile::tempdir().unwrap();
    earlier_data(base.path());
    let old = base.path().join("dev.s1post.desktop");

    let dir = home::data_dir(Some(base.path()), Some(&old), false).unwrap();

    assert_eq!(dir, base.path().join("dev.apivo.desktop"));
    assert_eq!(open(&dir).workspaces().unwrap().len(), 2);
}

#[test]
fn a_usual_folder_has_a_counterpart_under_the_earlier_name() {
    let base = Path::new("/base");
    for dev in [false, true] {
        let now = home::usual(base, dev);
        assert_eq!(home::earlier_of(&now), Some(home::earlier(base, dev)));
    }
    assert_eq!(home::earlier_of(Path::new("/own/dev")), None);
    assert_eq!(home::earlier_of(Path::new("/own")), None);
}

#[test]
fn the_window_keeps_its_place_and_a_newer_one_is_not_replaced() {
    let base = tempfile::tempdir().unwrap();
    home::bring_window_state(base.path());
    assert!(!base.path().join("dev.apivo.desktop").exists());
    earlier_data(base.path());
    let now = base.path().join("dev.apivo.desktop/.window-state.json");

    home::bring_window_state(base.path());
    assert_eq!(fs::read_to_string(&now).unwrap(), "{}");

    fs::write(&now, "moved since").unwrap();
    home::bring_window_state(base.path());
    assert_eq!(fs::read_to_string(&now).unwrap(), "moved since");
}

/// The first to run after the update can be a command, which leaves the folder as it finds it.
#[cfg(unix)]
#[test]
fn the_new_folder_is_as_private_as_the_old_one() {
    use std::os::unix::fs::PermissionsExt;
    let base = tempfile::tempdir().unwrap();
    earlier_data(base.path());

    let dir = home::data_dir(Some(base.path()), None, false).unwrap();

    let mode = fs::metadata(&dir).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o700, "{mode:o}");
}
