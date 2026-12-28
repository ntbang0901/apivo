//! Workspace mười nghìn request: lượt chụp sau không đọc lại file cũ, sửa một file thì gửi đúng một
//! phần tử.
//!
//! Mốc 100 ms chỉ có nghĩa khi máy rảnh và phần đọc file được tối ưu, nên chỉ kiểm khi được yêu cầu:
//! `S1POST_TIMING=1 cargo test -p s1post-sync --test sync ten_thousand
//! --config 'profile.dev.package.s1post-store.opt-level=3'`

use std::{fs, thread, time::Duration, time::Instant};

use s1post_store::Workspace;
use s1post_sync::{Base, MANIFEST, Snapshot, State, Tracked, operations};

/// Trạng thái của một máy đã khớp hết với server.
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
    let root = dir.path().join("lon");
    Workspace::create(&root, "Lớn").unwrap();
    for folder in 0..100 {
        let group = root.join(format!("collections/nhom-{folder:03}"));
        fs::create_dir_all(&group).unwrap();
        let file = format!("id: c-{folder}\nkind: collection\nname: Nhóm {folder}\n");
        fs::write(group.join("collection.yaml"), file).unwrap();
        for one in 0..99 {
            let file = format!(
                "id: r-{folder}-{one}\nkind: request\nname: Số {one}\nmethod: GET\nurl: https://a.test/{folder}/{one}\norder: {one}\n"
            );
            fs::write(group.join(format!("so-{one:02}.request.yaml")), file).unwrap();
        }
    }
    // File vừa ghi trong vòng hai giây thì luôn được đọc lại.
    thread::sleep(Duration::from_millis(2100));
    let mut ws = Workspace::open(&root).unwrap();
    let mut tracked = Tracked::default();

    let started = Instant::now();
    let first = tracked.snapshot(&mut ws).unwrap();
    let cold = started.elapsed();
    let started = Instant::now();
    let again = tracked.snapshot(&mut ws).unwrap();
    let warm = started.elapsed();
    println!("chụp lần đầu {cold:?}, lần hai {warm:?}");
    assert_eq!(first.len(), 10_001);
    assert_eq!(first, again);
    assert!(
        warm < cold / 2,
        "lần hai đọc lại file: {cold:?} rồi {warm:?}"
    );
    if std::env::var_os("S1POST_TIMING").is_some() {
        assert!(warm < Duration::from_millis(100), "lần hai mất {warm:?}");
    }

    let state = caught_up(&again);
    assert_eq!(operations(&state, &again), []);
    let path = root.join("collections/nhom-042/so-07.request.yaml");
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, text.replace("a.test", "b.test")).unwrap();
    let edited = tracked.snapshot(&mut ws).unwrap();
    let ops = operations(&state, &edited);
    let sent: Vec<&str> = ops.iter().map(|op| op.id.as_str()).collect();
    assert_eq!(sent, ["r-42-7"]);
    assert!(edited.contains_key(MANIFEST));
}
