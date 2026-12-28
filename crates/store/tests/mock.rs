//! A mock is an item standing at the outermost level like an environment, one folder per mock.

mod support;

use std::fs;

use s1post_store::{
    Doc, FaultEnd, Kind, MockAnswers, MockDoc, MockFaults, MockHelper, MockScenario, Place, Save,
    StoreError, Tree, Workspace,
};
use support::Shop;

fn mock(name: &str) -> Doc {
    Doc::Mock(Box::new(MockDoc {
        name: name.into(),
        ..MockDoc::default()
    }))
}

#[test]
fn a_new_mock_is_one_folder_with_a_short_file() {
    let mut shop = Shop::new();
    let id = shop
        .workspace
        .add(mock("Orders"), &Place::default())
        .unwrap();
    let path = shop.workspace.root().join("mocks/orders/mock.yaml");
    let text = fs::read_to_string(&path).unwrap();
    // Only what differs from the default is written, so someone reading a diff has nothing to
    // filter.
    let lines: Vec<&str> = text
        .lines()
        .filter(|line| !line.starts_with("order:"))
        .collect();
    let expected = format!(
        "kind: mock\nid: {id}\nname: Orders\nport: 4500\nscenarios:\n- name: default\n  default: true"
    );
    assert_eq!(
        lines,
        expected.lines().map(str::trim_end).collect::<Vec<_>>(),
        "{text}"
    );
    let reopened = Workspace::open(shop.workspace.root()).unwrap();
    assert_eq!(reopened.mocks(), [id.as_str()]);
    assert_eq!(reopened.get(&id).unwrap().kind, Kind::Mock);
    assert!(
        Workspace::own_paths(shop.workspace.root())
            .iter()
            .any(|own| own.ends_with("mocks"))
    );
}

#[test]
fn every_setting_and_unknown_keys_survive_a_round_trip() {
    let mut shop = Shop::new();
    let root = shop.workspace.root().to_owned();
    fs::create_dir_all(root.join("mocks/typed")).unwrap();
    fs::write(
        root.join("mocks/typed/mock.yaml"),
        "kind: mock\nid: typed\nname: Typed\ncollection: c1\nenvironment: e1\nport: 4600\ncors: false\nmatch: { body: true, headers: [X-Plan], loose: true }\naddress: { environment: e2, name: baseUrl }\nfuture: 1\nscenarios:\n  - name: slow-stock\n    pins: { r1: x1 }\n    faults: { delayMs: 2000, delayMaxMs: 4000, perMinute: 60, failFirst: 2, status: 503, chaosPercent: 10, end: hang, only: [\"POST /orders/*\"] }\n",
    )
    .unwrap();
    shop.workspace.reload().unwrap();
    let entry = shop.workspace.get("typed").unwrap();
    let Doc::Mock(doc) = entry.doc.as_ref() else {
        panic!("expected a mock: {entry:?}");
    };
    assert!(!doc.cors && doc.matching.body && doc.matching.loose);
    assert_eq!(doc.matching.headers, ["X-Plan"]);
    assert_eq!(doc.address.as_ref().unwrap().name, "baseUrl");
    assert_eq!(
        doc.scenarios,
        [MockScenario {
            name: "slow-stock".into(),
            default: false,
            pins: [("r1".to_owned(), "x1".to_owned())].into(),
            faults: MockFaults {
                delay_ms: Some(2000),
                delay_max_ms: Some(4000),
                per_minute: Some(60),
                fail_first: Some(2),
                status: Some(503),
                chaos_percent: Some(10),
                end: Some(FaultEnd::Hang),
                only: vec!["POST /orders/*".into()],
            },
            code: None,
        }]
    );
    let revision = entry.revision.clone();
    let doc = entry.doc.as_ref().clone();
    shop.workspace.save("typed", doc, Some(&revision)).unwrap();
    let text = fs::read_to_string(root.join("mocks/typed/mock.yaml")).unwrap();
    assert!(
        text.contains("future: 1") && text.contains("cors: false"),
        "{text}"
    );
}

#[test]
fn a_mock_file_missing_everything_still_opens() {
    let shop = Shop::new();
    let root = shop.workspace.root().to_owned();
    fs::create_dir_all(root.join("mocks/blank")).unwrap();
    fs::create_dir_all(root.join("mocks/broken")).unwrap();
    fs::write(root.join("mocks/blank/mock.yaml"), "name:\n").unwrap();
    fs::write(root.join("mocks/broken/mock.yaml"), "<<<<<<< HEAD\n").unwrap();
    let workspace = Workspace::open(&root).unwrap();
    assert_eq!(workspace.mocks().len(), 2);
    let broken = workspace
        .mocks()
        .iter()
        .map(|id| workspace.get(id).unwrap())
        .filter(|entry| entry.problem.is_some())
        .count();
    assert_eq!(broken, 1);
}

#[test]
fn copies_point_at_the_copied_collection_and_environment() {
    let mut shop = Shop::new();
    let tree = Tree {
        id: "m".into(),
        doc: Doc::Mock(Box::new(MockDoc {
            name: "M".into(),
            ..MockDoc::default()
        }))
        .into(),
        children: vec![],
    };
    let id = shop.workspace.insert(&tree, &Place::default()).unwrap();
    let copy = shop.workspace.duplicate(&id, "M 2").unwrap();
    assert_eq!(shop.workspace.mocks(), [id.as_str(), copy.as_str()]);
    let trash = tempfile::tempdir().unwrap();
    let removed = shop.workspace.remove(&copy, trash.path()).unwrap();
    assert_eq!(shop.workspace.mocks(), [id.as_str()]);
    assert_eq!(
        Workspace::peek(&removed).unwrap().get(&copy).unwrap().kind,
        Kind::Mock
    );
    let back = shop.workspace.restore(&removed, &Place::default()).unwrap();
    assert_eq!(back, copy);
    assert_eq!(shop.workspace.mocks(), [id.as_str(), copy.as_str()]);
}

#[test]
fn a_mock_cannot_sit_inside_a_collection() {
    let mut shop = Shop::new();
    let place = shop.root();
    let problem = shop.workspace.add(mock("stray"), &place).unwrap_err();
    assert!(problem.to_string().contains("mock"), "{problem}");
}

fn code_mock(name: &str, code: &str) -> Doc {
    Doc::Mock(Box::new(MockDoc {
        name: name.into(),
        answers: MockAnswers::Code,
        scenarios: vec![MockScenario {
            name: "default".into(),
            default: true,
            code: Some(code.into()),
            ..MockScenario::default()
        }],
        helpers: Some(vec![MockHelper {
            name: "rest".into(),
            code: "module.exports = 1".into(),
        }]),
        ..MockDoc::default()
    }))
}

fn mock_of(workspace: &Workspace, id: &str) -> MockDoc {
    match workspace.get(id).unwrap().doc.as_ref() {
        Doc::Mock(doc) => doc.as_ref().clone(),
        other => panic!("expected a mock: {other:?}"),
    }
}

#[test]
fn code_lives_in_js_files_beside_the_yaml() {
    let mut shop = Shop::new();
    let id = shop
        .workspace
        .add(
            code_mock("Cart", "// @endpoint GET /a\n"),
            &Place::default(),
        )
        .unwrap();
    let home = shop.workspace.root().join("mocks/cart");
    assert_eq!(
        fs::read_to_string(home.join("default.js")).unwrap(),
        "// @endpoint GET /a\n"
    );
    assert_eq!(
        fs::read_to_string(home.join("lib/rest.js")).unwrap(),
        "module.exports = 1"
    );
    let yaml = fs::read_to_string(home.join("mock.yaml")).unwrap();
    assert!(yaml.contains("answers: code"), "{yaml}");
    assert!(
        !yaml.contains("@endpoint") && !yaml.contains("helpers"),
        "{yaml}"
    );

    let reopened = Workspace::open(shop.workspace.root()).unwrap();
    let doc = mock_of(&reopened, &id);
    assert_eq!(
        doc.scenarios[0].code.as_deref(),
        Some("// @endpoint GET /a\n")
    );
    assert_eq!(doc.helpers.as_ref().unwrap()[0].name, "rest");

    // Duplicating, deleting and restoring all carry the code along.
    let copy = shop.workspace.duplicate(&id, "Cart 2").unwrap();
    assert_eq!(
        mock_of(&shop.workspace, &copy).scenarios[0].code,
        doc.scenarios[0].code
    );
    let trash = tempfile::tempdir().unwrap();
    let removed = shop.workspace.remove(&copy, trash.path()).unwrap();
    shop.workspace.restore(&removed, &Place::default()).unwrap();
    assert!(mock_of(&shop.workspace, &copy).helpers.unwrap().len() == 1);
}

#[test]
fn a_copy_of_a_mock_has_the_files_its_code_reads() {
    let mut shop = Shop::new();
    let doc = code_mock("Cart", "module.exports = require('./data/sub/item.json')");
    let id = shop.workspace.add(doc, &Place::default()).unwrap();
    let mocks = shop.workspace.root().join("mocks");
    fs::create_dir_all(mocks.join("cart/data/sub")).unwrap();
    fs::write(mocks.join("cart/data/sub/item.json"), "[1]").unwrap();
    fs::create_dir_all(mocks.join("_lib")).unwrap();
    fs::write(mocks.join("_lib/price.js"), "").unwrap();

    let copy = shop.workspace.duplicate(&id, "Cart 2").unwrap();

    let home = shop.workspace.get(&copy).unwrap().path.clone();
    let home = home.parent().unwrap();
    let text = fs::read_to_string(home.join("data/sub/item.json")).unwrap();
    assert_eq!(text, "[1]");
    // After copying, the duplicate can still be saved, and is not treated as changed from outside.
    let entry = shop.workspace.get(&copy).unwrap();
    let (revision, doc) = (entry.revision.clone(), entry.doc.as_ref().clone());
    shop.workspace.save(&copy, doc, Some(&revision)).unwrap();
    assert!(!home.join("price.js").exists());
}

#[test]
fn an_outside_edit_of_a_script_is_seen_and_never_overwritten() {
    let mut shop = Shop::new();
    let id = shop
        .workspace
        .add(code_mock("Cart", "return 1"), &Place::default())
        .unwrap();
    let root = shop.workspace.root().to_owned();
    let entry = shop.workspace.get(&id).unwrap();
    let (revision, doc) = (entry.revision.clone(), entry.doc.as_ref().clone());

    fs::write(
        root.join("mocks/cart/default.js"),
        "return 2 // edited outside",
    )
    .unwrap();
    let mut edited = doc.clone();
    if let Doc::Mock(mock) = &mut edited {
        mock.scenarios[0].code = Some("return 3".into());
    }
    let refused = shop.workspace.save(&id, edited.clone(), Some(&revision));
    assert!(
        matches!(refused, Err(StoreError::Conflict { .. })),
        "{refused:?}"
    );

    let change = shop.workspace.reload().unwrap();
    assert_eq!(change.changed, std::slice::from_ref(&id));
    assert_eq!(
        mock_of(&shop.workspace, &id).scenarios[0].code.as_deref(),
        Some("return 2 // edited outside")
    );
    let revision = shop.workspace.get(&id).unwrap().revision.clone();
    shop.workspace.save(&id, edited, Some(&revision)).unwrap();
    assert_eq!(
        fs::read_to_string(root.join("mocks/cart/default.js")).unwrap(),
        "return 3"
    );
}

#[test]
fn stray_scripts_become_scenarios_and_only_removed_ones_are_deleted() {
    let mut shop = Shop::new();
    let id = shop
        .workspace
        .add(code_mock("Cart", "return 1"), &Place::default())
        .unwrap();
    let home = shop.workspace.root().join("mocks/cart");
    fs::write(home.join("sold-out.js"), "return 409").unwrap();
    fs::write(home.join("Notes.js"), "not a scenario").unwrap();
    fs::create_dir_all(shop.workspace.root().join("mocks/_lib")).unwrap();
    shop.workspace.reload().unwrap();
    assert_eq!(shop.workspace.mocks().len(), 1);
    let mut doc = mock_of(&shop.workspace, &id);
    let names: Vec<_> = doc.scenarios.iter().map(|one| one.name.clone()).collect();
    assert_eq!(names, ["default", "sold-out"]);

    // A copy read from YAML alone has no code: writing it must not delete any file.
    let mut bare = doc.clone();
    bare.helpers = None;
    bare.scenarios.iter_mut().for_each(|one| one.code = None);
    shop.workspace
        .save(&id, Doc::Mock(Box::new(bare)), None)
        .unwrap();
    assert!(home.join("default.js").is_file() && home.join("lib/rest.js").is_file());

    doc.scenarios.retain(|one| one.name == "default");
    doc.helpers = Some(vec![]);
    let revision = shop.workspace.get(&id).unwrap().revision.clone();
    shop.workspace
        .save_all(vec![Save {
            id: id.clone(),
            doc: Doc::Mock(Box::new(doc)),
            expected: Some(revision),
        }])
        .unwrap();
    assert!(!home.join("sold-out.js").exists() && !home.join("lib/rest.js").exists());
    assert!(home.join("default.js").is_file() && home.join("Notes.js").is_file());
}

#[test]
fn a_changed_data_file_changes_the_revision() {
    let mut shop = Shop::new();
    let id = shop
        .workspace
        .add(code_mock("Cart", "return 1"), &Place::default())
        .unwrap();
    let before = shop.workspace.get(&id).unwrap().revision.clone();
    let data = shop.workspace.root().join("mocks/cart/data");
    fs::create_dir_all(&data).unwrap();
    fs::write(data.join("items.csv"), "id\n1\n").unwrap();
    assert_eq!(
        shop.workspace.reload().unwrap().changed,
        std::slice::from_ref(&id)
    );
    assert_ne!(shop.workspace.get(&id).unwrap().revision, before);
}

#[test]
fn a_script_name_cannot_point_outside_the_folder() {
    let mut shop = Shop::new();
    let mut doc = code_mock("Cart", "return 1");
    if let Doc::Mock(mock) = &mut doc {
        mock.scenarios[0].name = "../outside".into();
    }
    let refused = shop.workspace.add(doc, &Place::default());
    assert!(
        matches!(refused, Err(StoreError::Refused(_))),
        "{refused:?}"
    );
    assert!(shop.workspace.mocks().is_empty());
}

/// A write failing on one file halfway, as on a full disk or lost permission: no code file is left
/// truncated or lost.
#[cfg(unix)]
#[test]
fn a_save_stopped_halfway_loses_no_code() {
    use std::os::unix::fs::PermissionsExt;

    let mut shop = Shop::new();
    let id = shop
        .workspace
        .add(code_mock("Cart", "return 1"), &Place::default())
        .unwrap();
    let home = shop.workspace.root().join("mocks/cart");
    let before = mock_of(&shop.workspace, &id);
    let yaml = fs::read_to_string(home.join("mock.yaml")).unwrap();
    let mut doc = before.clone();
    doc.port = 4999;
    doc.scenarios[0].code = Some("return 2".into());
    doc.helpers.as_mut().unwrap()[0].code = "// new".into();

    let lock = |mode| fs::set_permissions(home.join("lib"), fs::Permissions::from_mode(mode));
    lock(0o500).unwrap();
    let failed = shop.workspace.save(&id, Doc::Mock(Box::new(doc)), None);
    lock(0o700).unwrap();
    assert!(failed.is_err());
    // A leftover draft of an interrupted write is not code.
    fs::write(home.join(".s1post-1-1.tmp"), "retu").unwrap();

    shop.workspace.reload().unwrap();
    let after = mock_of(&shop.workspace, &id);
    assert_eq!(fs::read_to_string(home.join("mock.yaml")).unwrap(), yaml);
    assert_eq!(after.scenarios.len(), 1);
    assert_eq!(after.scenarios[0].code.as_deref(), Some("return 2"));
    assert_eq!(after.helpers, before.helpers);
}

/// A mock folder taken from git can hold a symlink pointing outside the workspace.
#[cfg(unix)]
#[test]
fn symlinks_never_lead_out_of_the_workspace() {
    use std::os::unix::fs::symlink;

    let mut shop = Shop::new();
    let id = shop
        .workspace
        .add(code_mock("Cart", "return 1"), &Place::default())
        .unwrap();
    let home = shop.workspace.root().join("mocks/cart");
    let outside = tempfile::tempdir().unwrap();
    let away = outside.path().join("secret.js");
    fs::write(&away, "// private to this machine").unwrap();
    fs::remove_file(home.join("default.js")).unwrap();
    fs::remove_dir_all(home.join("lib")).unwrap();
    symlink(&away, home.join("default.js")).unwrap();
    symlink(outside.path(), home.join("lib")).unwrap();
    shop.workspace.reload().unwrap();
    let mut doc = mock_of(&shop.workspace, &id);
    assert_eq!(doc.scenarios[0].code, None);
    assert_eq!(doc.helpers, Some(vec![]));

    doc.helpers = Some(vec![MockHelper {
        name: "new".into(),
        code: "exports.a = 1".into(),
    }]);
    let refused = shop
        .workspace
        .save(&id, Doc::Mock(Box::new(doc)), None)
        .unwrap_err();
    assert!(refused.to_string().contains("symlink"), "{refused}");
    assert!(!outside.path().join("new.js").exists());
    assert_eq!(
        fs::read_to_string(&away).unwrap(),
        "// private to this machine"
    );
}
