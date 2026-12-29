//! A workspace made under the earlier name of the app stays usable, and is only renamed on request.

use std::{fs, path::Path};

use apivo_store::{
    FindingCode, Manifest, StoreError, Workspace, is_shared_path, lint, manifest_in, shared_file_in,
};

const EARLIER: &str = "# Shared by the whole team\ns1post: 1\nid: w1\nname: Cửa hàng 🚀\n";

fn earlier() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("s1post.yaml"), EARLIER).unwrap();
    dir
}

fn read(root: &Path, path: &str) -> String {
    fs::read_to_string(root.join(path)).unwrap()
}

#[test]
fn a_new_workspace_uses_the_current_names() {
    let dir = tempfile::tempdir().unwrap();
    Workspace::create(dir.path(), "New").unwrap();
    assert!(read(dir.path(), "apivo.yaml").starts_with("apivo: 1\n"));
    assert!(!dir.path().join("s1post.yaml").exists());
    assert_eq!(shared_file_in(dir.path()), ".apivo-scan");
}

#[test]
fn an_earlier_workspace_opens_and_keeps_its_file_and_key_when_edited() {
    let dir = earlier();
    assert!(Workspace::is_workspace(dir.path()));
    assert!(matches!(
        Workspace::create(dir.path(), "Again"),
        Err(StoreError::Refused(_))
    ));
    let mut space = Workspace::open(dir.path()).unwrap();
    assert_eq!(space.manifest().name, "Cửa hàng 🚀");

    let renamed = Manifest {
        name: "Kho".into(),
        ..space.manifest().clone()
    };
    space.set_manifest(renamed).unwrap();

    let written = read(dir.path(), "s1post.yaml");
    assert!(written.contains("s1post: 1\n"), "{written}");
    assert!(written.contains("name: Kho"), "{written}");
    assert!(!written.contains("apivo"), "{written}");
    assert!(!dir.path().join("apivo.yaml").exists());
    assert_eq!(shared_file_in(dir.path()), ".s1post-scan");
    assert!(is_shared_path(".s1post-scan") && is_shared_path(".apivo-scan"));
}

#[test]
fn a_newer_format_is_refused_under_either_key() {
    for (name, text) in [
        ("s1post.yaml", "s1post: 99\nid: a\nname: b\n"),
        ("apivo.yaml", "apivo: 99\nid: a\nname: b\n"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(name), text).unwrap();
        assert!(matches!(
            Workspace::open(dir.path()),
            Err(StoreError::Newer(99))
        ));
    }
}

#[test]
fn renaming_keeps_the_text_and_takes_the_scan_list_along() {
    let dir = earlier();
    let root = dir.path();
    fs::write(root.join(".s1post-scan"), "{\"salt\":\"x\",\"ignored\":[]}").unwrap();
    fs::write(root.join(".gitignore"), ".s1post-*\n!.s1post-scan\n").unwrap();
    let mut space = Workspace::open(root).unwrap();

    space.rename_manifest().unwrap();

    assert_eq!(manifest_in(root), "apivo.yaml");
    assert_eq!(
        read(root, "apivo.yaml"),
        EARLIER.replace("s1post: 1", "apivo: 1")
    );
    assert!(!root.join("s1post.yaml").exists());
    assert!(!root.join(".s1post-scan").exists());
    assert_eq!(read(root, ".apivo-scan"), "{\"salt\":\"x\",\"ignored\":[]}");
    assert_eq!(
        read(root, ".gitignore"),
        ".s1post-*\n!.s1post-scan\n.apivo-*\n!.apivo-scan\n"
    );
    assert_eq!(space.manifest().format, 1);
    assert!(Workspace::open(root).is_ok());
}

#[test]
fn renaming_never_replaces_a_file_already_under_the_new_name() {
    let dir = earlier();
    let mut space = Workspace::open(dir.path()).unwrap();
    fs::write(dir.path().join("apivo.yaml"), "apivo: 1\nid: w2\nname: x\n").unwrap();
    assert!(space.rename_manifest().is_err());
    assert_eq!(read(dir.path(), "s1post.yaml"), EARLIER);
    // With both there, the current one is the workspace and the other is pointed out.
    let found = lint(dir.path(), None);
    let left = found.iter().find(|one| one.path == "s1post.yaml");
    assert_eq!(left.map(|one| one.code), Some(FindingCode::LeftoverFile));
}

/// People edit this file by hand, and Git merges it.
#[test]
fn renaming_leaves_a_readable_file_however_the_old_one_was_written() {
    for text in [
        "{s1post: 1, id: w1, name: Kho}\n",
        "---\n{s1post: 1, id: w1, name: Kho}\n",
        "---\n's1post': 1\nid: w1\nname: Kho\n",
        "%YAML 1.2\n---\n\"s1post\": 1\nid: w1\nname: Kho\n",
        "\u{feff}s1post: 1\r\nid: w1\r\nname: Kho\r\n",
        "id: w1\nname: Kho\n",
        "s1post : 1\nid: w1\nname: Kho\n",
    ] {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("s1post.yaml"), text).unwrap();
        let mut space = Workspace::open(dir.path()).unwrap_or_else(|why| panic!("{text}: {why}"));

        space.rename_manifest().unwrap();

        let opened = Workspace::open(dir.path()).unwrap_or_else(|why| panic!("{text}: {why}"));
        let written = read(dir.path(), "apivo.yaml");
        assert_eq!(opened.manifest().id, "w1", "{text} became {written}");
        assert_eq!(opened.manifest().name, "Kho", "{text} became {written}");
        assert_eq!(opened.manifest().format, 1, "{text} became {written}");
        assert!(!written.contains("s1post"), "{text} became {written}");
    }
}

#[test]
fn renaming_a_file_that_was_just_broken_changes_nothing() {
    let dir = earlier();
    fs::write(dir.path().join(".s1post-scan"), "{}").unwrap();
    let mut space = Workspace::open(dir.path()).unwrap();
    let broken = "<<<<<<< HEAD\ns1post: 1\n=======\nid: w1\n";
    fs::write(dir.path().join("s1post.yaml"), broken).unwrap();

    assert!(space.rename_manifest().is_err());

    assert_eq!(read(dir.path(), "s1post.yaml"), broken);
    assert!(!dir.path().join("apivo.yaml").exists());
    assert!(dir.path().join(".s1post-scan").exists());
}
