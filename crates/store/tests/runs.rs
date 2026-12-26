//! Cách chạy đã đặt tên nằm chung file với collection.

use std::sync::Arc;

use s1post_store::{CollectionDoc, Doc, RunConfig, RunStop, Tree, as_yaml, picked_by_tags};

fn shop(runs: Vec<RunConfig>) -> Tree {
    let request = Tree {
        id: "dat-hang".into(),
        ..Tree::leaf(Doc::Request(Box::default()))
    };
    Tree {
        id: "cua-hang".into(),
        doc: Arc::new(Doc::Collection(CollectionDoc {
            name: "Cửa hàng".into(),
            runs,
            ..CollectionDoc::default()
        })),
        children: vec![request],
    }
}

#[test]
fn only_what_differs_from_the_usual_is_written() {
    let config = RunConfig {
        name: "Kiểm tra nhanh 🚀".into(),
        tags: vec!["khói".into()],
        stop: RunStop::OnFailure,
        keep_variables: false,
        ..RunConfig::default()
    };
    let yaml = as_yaml(&shop(vec![config.clone()]).doc).unwrap();
    assert_eq!(
        yaml,
        "name: Cửa hàng\nruns:\n- name: Kiểm tra nhanh 🚀\n  tags:\n  - khói\n  stop: onFailure\n  keepVariables: false\n"
    );
    let shown = serde_json::to_value(&config).unwrap();
    assert_eq!(shown["threads"], 1);
    assert_eq!(serde_json::from_value::<RunConfig>(shown).unwrap(), config);
}

#[test]
fn what_a_newer_app_wrote_is_kept() {
    let text = serde_json::json!({ "name": "Tải", "threads": 3, "load": { "users": 20 } });
    let config: RunConfig = serde_json::from_value(text.clone()).unwrap();
    assert_eq!(config.extra["load"]["users"], 20);
    let doc = shop(vec![config]).doc;
    assert!(as_yaml(&doc).unwrap().contains("users: 20"));
}

#[test]
fn a_copy_runs_its_own_requests() {
    let config = RunConfig {
        skip: vec!["dat-hang".into(), "đã xóa".into()],
        order: vec!["dat-hang".into()],
        ..RunConfig::default()
    };
    let copy = Tree::with_new_ids(&[shop(vec![config])]).remove(0);
    let Doc::Collection(doc) = copy.doc.as_ref() else {
        panic!("không còn là collection");
    };
    let request = copy.children[0].id.clone();
    assert_ne!(request, "dat-hang");
    assert_eq!(doc.runs[0].skip, [request.clone(), "đã xóa".into()]);
    assert_eq!(doc.runs[0].order, [request]);
}

#[test]
fn labels_choose_and_exclude() {
    let list = |tags: &[&str]| tags.iter().map(ToString::to_string).collect::<Vec<_>>();
    let config = |tags: &[&str], skip: &[&str]| RunConfig {
        tags: list(tags),
        skip_tags: list(skip),
        ..RunConfig::default()
    };
    for (config, tags, picked) in [
        (config(&[], &[]), &[][..], true),
        (config(&["a", "b"], &[]), &["b"], true),
        (config(&["a"], &[]), &["b"], false),
        (config(&["a"], &["chậm"]), &["a", "chậm"], false),
        (config(&[], &["chậm"]), &[], true),
    ] {
        assert_eq!(picked_by_tags(&config, &list(tags)), picked);
    }
}
