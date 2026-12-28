//! A workspace of ten thousand requests: the next snapshot does not reread old files, and editing
//! one file sends exactly one item.
//! --config 'profile.dev.package.s1post-store.opt-level=3'`

use std::{fs, thread, time::Duration, time::Instant};

use s1post_store::Workspace;
use s1post_sync::{Base, MANIFEST, Snapshot, State, Tracked, operations};

/// The state of a machine fully in step with the server.
fn caught_up(tree: &Snapshot) -> State {
    let base = tree.iter().map(|(id, node)| {
        let base = Base {
            kind: node.kind.clone(),
            place: node.place.clone(),
            content: node.content.clone(),
            content_rev: 1,
            place_rev: 1,
            deleted: false,
        };
        (id.clone(), base)
    });
    State {
        base: base.collect(),
        ..State::default()
    }
}

#[test]
fn ten_thousand_requests_are_read_once_and_one_edit_sends_one_item() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("big");
    Workspace::create(&root, "Big").unwrap();
    for folder in 0..100 {
        let group = root.join(format!("collections/group-{folder:03}"));
        fs::create_dir_all(&group).unwrap();
        let file = format!("id: c-{folder}\nkind: collection\nname: Group {folder}\n");
        fs::write(group.join("collection.yaml"), file).unwrap();
        for one in 0..99 {
            let file = format!(
                "id: r-{folder}-{one}\nkind: request\nname: Number {one}\nmethod: GET\nurl: https://a.test/{folder}/{one}\norder: {one}\n"
            );
            fs::write(group.join(format!("no-{one:02}.request.yaml")), file).unwrap();
        }
    }
    // A file written within the last two seconds is always read again.
    thread::sleep(Duration::from_millis(2100));
    let mut ws = Workspace::open(&root).unwrap();
    let mut tracked = Tracked::default();

    let started = Instant::now();
    let first = tracked.snapshot(&mut ws).unwrap();
    let cold = started.elapsed();
    let started = Instant::now();
    let again = tracked.snapshot(&mut ws).unwrap();
    let warm = started.elapsed();
    println!("first snapshot {cold:?}, second {warm:?}");
    assert_eq!(first.len(), 10_001);
    assert_eq!(first, again);
    assert!(
        warm < cold / 2,
        "the second snapshot reread files: {cold:?} then {warm:?}"
    );
    if std::env::var_os("S1POST_TIMING").is_some() {
        assert!(
            warm < Duration::from_millis(100),
            "the second snapshot took {warm:?}"
        );
    }

    let state = caught_up(&again);
    assert_eq!(operations(&state, &again), []);
    let path = root.join("collections/group-042/no-07.request.yaml");
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, text.replace("a.test", "b.test")).unwrap();
    let edited = tracked.snapshot(&mut ws).unwrap();
    let ops = operations(&state, &edited);
    let sent: Vec<&str> = ops.iter().map(|op| op.id.as_str()).collect();
    assert_eq!(sent, ["r-42-7"]);
    assert!(edited.contains_key(MANIFEST));
}
