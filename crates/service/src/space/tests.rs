use std::{fs, sync::Arc, time::Duration};

use s1post_local::FileKey;
use s1post_store::Workspace;

use super::*;
use crate::{Options, Shell};

/// Between the directory leaving and the new place opening, the file watcher may still call here.
#[tokio::test]
async fn a_folder_the_app_itself_is_moving_is_not_told_as_lost() {
    let dir = tempfile::tempdir().unwrap();
    let app = App::start(Options {
        data_dir: dir.path().join("may-nay"),
        key: Arc::new(FileKey(dir.path().join("key"))),
        shell: Shell::Off,
        program: None,
        bin_dirs: vec![],
    })
    .unwrap();
    let (old, new) = (dir.path().join("cu"), dir.path().join("moi"));
    let files = Workspace::create(old.clone(), "Kho").unwrap();
    let space = Space::quiet(&app, "w".into(), files).unwrap();
    let mut events = app.events();
    let mut lost_said = async || {
        let wait = Duration::from_millis(50);
        let mut said = false;
        while let Ok(Some(one)) = tokio::time::timeout(wait, events.next()).await {
            said |= matches!(one.event, AppEvent::WorkspaceLost);
        }
        said
    };

    space.move_away(|| fs::rename(&old, &new)).unwrap();
    assert!(space.edit(&app, Workspace::reload).is_err());
    assert!(!lost_said().await);

    // A directory the user moved themselves must still be reported.
    fs::rename(&new, &old).unwrap();
    space.edit(&app, Workspace::reload).unwrap();
    fs::rename(&old, &new).unwrap();
    assert!(space.edit(&app, Workspace::reload).is_err());
    assert!(lost_said().await);
}
