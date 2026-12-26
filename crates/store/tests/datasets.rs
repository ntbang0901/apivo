//! Dataset là một file YAML đứng riêng trong `datasets/`.

use std::fs;

use s1post_store::{
    DatasetDoc, Doc, Kind, Place, ReadOptions, SourceDoc, SourceKind, ViewDoc, Workspace,
};

fn dataset(name: &str) -> Doc {
    Doc::Dataset(Box::new(DatasetDoc {
        name: name.into(),
        sources: vec![SourceDoc {
            id: "s".into(),
            name: "khach".into(),
            kind: SourceKind::File,
            path: "datasets/files/khach.csv".into(),
            read: ReadOptions::default(),
            extra: Default::default(),
        }],
        views: vec![ViewDoc {
            id: "v".into(),
            name: "khách Hà Nội".into(),
            query: "SELECT * FROM khach WHERE city = 'Hà Nội'".into(),
            ..ViewDoc::default()
        }],
        ..DatasetDoc::default()
    }))
}

fn workspace() -> (tempfile::TempDir, Workspace) {
    let dir = tempfile::tempdir().unwrap();
    let workspace = Workspace::create(dir.path(), "Thử").unwrap();
    (dir, workspace)
}

#[test]
fn a_dataset_is_saved_beside_collections_and_comes_back_after_reopening() {
    let (dir, mut workspace) = workspace();
    let id = workspace
        .add(dataset("Khách hàng"), &Place::default())
        .unwrap();
    let text = fs::read_to_string(dir.path().join("datasets/khach-hang.yaml")).unwrap();
    assert!(text.starts_with("kind: dataset\n"), "{text}");
    assert!(!text.contains("csv:"), "{text}");
    fs::create_dir_all(dir.path().join("datasets/files")).unwrap();
    fs::write(dir.path().join("datasets/files/la.yaml"), "name: dữ liệu\n").unwrap();

    let reopened = Workspace::open(dir.path()).unwrap();
    assert_eq!(reopened.datasets(), std::slice::from_ref(&id));
    assert_eq!(reopened.get(&id).unwrap().kind, Kind::Dataset);
    assert_eq!(*reopened.get(&id).unwrap().doc, dataset("Khách hàng"));
    assert!(Workspace::own_paths(dir.path()).contains(&dir.path().join("datasets")));
}

#[test]
fn hand_written_parts_without_an_id_keep_the_same_one_every_time() {
    let (dir, _) = workspace();
    fs::create_dir_all(dir.path().join("datasets")).unwrap();
    fs::write(
        dir.path().join("datasets/tay.yaml"),
        "name: Viết tay\nsources:\n  - name: a\n    path: a.csv\n  - name: b\n    path: b.csv\nviews:\n  - name: a\n    query: SELECT 1\n",
    )
    .unwrap();
    let ids = || {
        let workspace = Workspace::open(dir.path()).unwrap();
        let entry = workspace.get(&workspace.datasets()[0]).unwrap();
        let Doc::Dataset(doc) = entry.doc.as_ref() else {
            panic!("không phải dataset");
        };
        let sources = doc.sources.iter().map(|source| source.id.clone());
        sources
            .chain(doc.views.iter().map(|view| view.id.clone()))
            .collect::<Vec<_>>()
    };
    let first = ids();
    assert_eq!(first, ids());
    assert_eq!(first.len(), 3);
    assert!(first.iter().all(|id| !id.is_empty()));
    assert!(first[0] != first[1] && first[0] != first[2]);
}

#[test]
fn a_view_cannot_take_the_name_of_a_source() {
    let (_dir, mut workspace) = workspace();
    let Doc::Dataset(mut doc) = dataset("Khách") else {
        panic!("không phải dataset");
    };
    doc.views[0].name = "KHACH".into();
    let refused = workspace.add(Doc::Dataset(doc), &Place::default());
    let said = refused.unwrap_err().to_string();
    assert!(
        said.contains("view KHACH trùng tên với một nguồn"),
        "{said}"
    );
}

#[test]
fn a_broken_file_still_shows_up_with_the_line_that_is_wrong() {
    let (dir, mut workspace) = workspace();
    let id = workspace.add(dataset("Khách"), &Place::default()).unwrap();
    let path = dir.path().join("datasets/khach.yaml");
    fs::write(&path, "name: Khách\nsources: [\n").unwrap();
    workspace.reload().unwrap();
    let entry = workspace.get(&id).unwrap();
    assert!(entry.problem.as_ref().unwrap().line.is_some());
}

#[test]
fn a_git_conflict_is_named_with_the_line_where_it_starts() {
    let (dir, mut workspace) = workspace();
    let id = workspace.add(dataset("Khách"), &Place::default()).unwrap();
    fs::write(
        dir.path().join("datasets/khach.yaml"),
        "name: Khách\n<<<<<<< HEAD\ndescription: a\n=======\ndescription: b\n>>>>>>> nhanh\n",
    )
    .unwrap();
    workspace.reload().unwrap();
    let problem = workspace.get(&id).unwrap().problem.clone().unwrap();
    assert!(problem.message.contains("xung đột Git"), "{problem:?}");
    assert_eq!(problem.line, Some(2));
}

const WITH_NOTES: &str = "\
# Dataset của nhóm bán hàng
name: Khách
sources:
  # lấy từ kế toán
  - name: khach
    path: \"a.csv\" # bản \"tháng 3\"
  # bảng cũ
  - name: cu
    path: b.csv
views:
  - name: huế
    # chỉ khách Huế
    query: |
      SELECT 1
      # nằm trong câu
# hết
";

#[test]
fn hand_written_comments_stay_when_the_app_writes_the_file() {
    let (dir, mut workspace) = workspace();
    let path = dir.path().join("datasets/khach.yaml");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, WITH_NOTES).unwrap();
    workspace.reload().unwrap();
    let id = workspace.datasets()[0].clone();
    let Doc::Dataset(mut doc) = workspace.get(&id).unwrap().doc.as_ref().clone() else {
        panic!("không phải dataset");
    };
    doc.description = "mới".into();
    doc.sources.remove(1);
    workspace
        .save(&id, Doc::Dataset(doc.clone()), None)
        .unwrap();

    let text = fs::read_to_string(&path).unwrap();
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let after = |note: &str| {
        let at = lines.iter().position(|line| *line == note);
        lines[at.unwrap_or_else(|| panic!("mất {note}: {text}")) + 1]
    };
    assert_eq!(lines[0], "# Dataset của nhóm bán hàng", "{text}");
    assert!(after("# lấy từ kế toán").starts_with("- id:"), "{text}");
    assert!(after("# chỉ khách Huế").starts_with("query:"), "{text}");
    assert!(text.contains("path: a.csv # bản \"tháng 3\""), "{text}");
    // Nguồn đã bớt thì chú thích của nó vẫn còn, nằm cuối file.
    assert!(
        lines.ends_with(&["# bảng cũ", "# hết"]) || lines.ends_with(&["# hết", "# bảng cũ"]),
        "{text}"
    );
    assert_eq!(text.matches("# nằm trong câu").count(), 1, "{text}");
    workspace.reload().unwrap();
    assert_eq!(*workspace.get(&id).unwrap().doc, Doc::Dataset(doc.clone()));

    // File nằm ngoài workspace cũng vậy.
    s1post_store::write_dataset_file(&path, &id, &doc).unwrap();
    assert_eq!(
        fs::read_to_string(&path).unwrap().matches('#').count(),
        text.matches('#').count()
    );
}

#[test]
fn a_removed_dataset_returns_with_its_parts() {
    let (dir, mut workspace) = workspace();
    let id = workspace.add(dataset("Khách"), &Place::default()).unwrap();
    let removed = workspace.remove(&id, &dir.path().join(".trash")).unwrap();
    assert!(workspace.datasets().is_empty());
    let back = workspace.restore(&removed, &removed.place).unwrap();
    assert_eq!(back, id);
    assert_eq!(*workspace.get(&id).unwrap().doc, dataset("Khách"));
}
