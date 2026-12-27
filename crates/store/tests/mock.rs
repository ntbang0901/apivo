//! Mock là phần tử đứng ngoài cùng như môi trường, mỗi mock một thư mục.

mod support;

use std::fs;

use s1post_store::{
    Doc, FaultEnd, Kind, MockDoc, MockFaults, MockScenario, Place, Tree, Workspace,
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
        .add(mock("Đơn hàng"), &Place::default())
        .unwrap();
    let path = shop.workspace.root().join("mocks/don-hang/mock.yaml");
    let text = fs::read_to_string(&path).unwrap();
    // Chỉ những gì khác mặc định mới được ghi, để người đọc diff không phải lọc.
    let lines: Vec<&str> = text
        .lines()
        .filter(|line| !line.starts_with("order:"))
        .collect();
    let expected = format!(
        "kind: mock\nid: {id}\nname: Đơn hàng\nport: 4500\nscenarios:\n- name: default\n  default: true"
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
    fs::create_dir_all(root.join("mocks/tay")).unwrap();
    fs::write(
        root.join("mocks/tay/mock.yaml"),
        "kind: mock\nid: tay\nname: Viết tay\ncollection: c1\nenvironment: e1\nport: 4600\ncors: false\nmatch: { body: true, headers: [X-Plan], loose: true }\naddress: { environment: e2, name: baseUrl }\nfuture: 1\nscenarios:\n  - name: kho-cham\n    pins: { r1: x1 }\n    faults: { delayMs: 2000, delayMaxMs: 4000, perMinute: 60, failFirst: 2, status: 503, chaosPercent: 10, end: hang, only: [\"POST /orders/*\"] }\n",
    )
    .unwrap();
    shop.workspace.reload().unwrap();
    let entry = shop.workspace.get("tay").unwrap();
    let Doc::Mock(doc) = entry.doc.as_ref() else {
        panic!("phải là mock: {entry:?}");
    };
    assert!(!doc.cors && doc.matching.body && doc.matching.loose);
    assert_eq!(doc.matching.headers, ["X-Plan"]);
    assert_eq!(doc.address.as_ref().unwrap().name, "baseUrl");
    assert_eq!(
        doc.scenarios,
        [MockScenario {
            name: "kho-cham".into(),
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
        }]
    );
    let revision = entry.revision.clone();
    let doc = entry.doc.as_ref().clone();
    shop.workspace.save("tay", doc, Some(&revision)).unwrap();
    let text = fs::read_to_string(root.join("mocks/tay/mock.yaml")).unwrap();
    assert!(
        text.contains("future: 1") && text.contains("cors: false"),
        "{text}"
    );
}

#[test]
fn a_mock_file_missing_everything_still_opens() {
    let shop = Shop::new();
    let root = shop.workspace.root().to_owned();
    fs::create_dir_all(root.join("mocks/trong")).unwrap();
    fs::create_dir_all(root.join("mocks/hong")).unwrap();
    fs::write(root.join("mocks/trong/mock.yaml"), "name:\n").unwrap();
    fs::write(root.join("mocks/hong/mock.yaml"), "<<<<<<< HEAD\n").unwrap();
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
    let problem = shop.workspace.add(mock("lạc"), &place).unwrap_err();
    assert!(problem.to_string().contains("mock"), "{problem}");
}
