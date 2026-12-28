use std::{fs, path::Path};

use s1post_store::{Finding, FindingCode, Fix, Workspace, apply_fix, lint};

fn put(root: &Path, path: &str, text: &str) {
    let full = root.join(path);
    fs::create_dir_all(full.parent().unwrap()).unwrap();
    fs::write(full, text).unwrap();
}

fn workspace() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    put(
        dir.path(),
        "s1post.yaml",
        "s1post: 1\nid: w\nname: Depot\nenvironment: e1\n",
    );
    put(
        dir.path(),
        "collections/a/collection.yaml",
        "kind: collection\nid: c1\nname: A\n",
    );
    dir
}

fn told(findings: &[Finding]) -> Vec<(&str, FindingCode, Option<u64>)> {
    findings
        .iter()
        .map(|one| (one.path.as_str(), one.code, one.line))
        .collect()
}

#[test]
fn a_healthy_workspace_has_nothing_to_report() {
    let dir = workspace();
    put(
        dir.path(),
        "collections/a/b.yaml",
        "kind: request\nid: r1\nname: B\nurl: u\nx-note: mine\n",
    );
    assert_eq!(lint(dir.path(), Some(&[])), []);
}

#[test]
fn broken_files_say_where_and_why() {
    let dir = workspace();
    let root = dir.path();
    put(
        root,
        "collections/a/wrong.yaml",
        "kind: request\nname: x\nurl: {{host}}\n",
    );
    put(
        root,
        "collections/a/merge.yaml",
        "kind: request\n<<<<<<< HEAD\nname: x\n=======\nname: y\n>>>>>>> b\n",
    );
    put(root, "environments/fresh.yaml", "name: [\n");
    let found = lint(root, None);
    assert_eq!(
        told(&found),
        [
            (
                "collections/a/merge.yaml",
                FindingCode::ConflictMarkers,
                Some(2)
            ),
            ("collections/a/wrong.yaml", FindingCode::Broken, Some(3)),
            (
                "environments/fresh.yaml",
                FindingCode::Broken,
                found[2].line
            ),
        ]
    );
    assert!(
        found[1].message.contains("must be quoted"),
        "{}",
        found[1].message
    );
}

#[test]
fn copied_ids_and_unknown_keys_are_fixed_without_losing_anything() {
    let dir = workspace();
    let root = dir.path();
    put(
        root,
        "collections/a/b.yaml",
        "kind: request\nid: r1\nname: B\n",
    );
    put(
        root,
        "collections/a/c.yaml",
        "# kept comment\nkind: request\nid: r1\nname: C\nheader:\n- name: a\n  value: b\nurl: u\n",
    );
    let found = lint(root, None);
    assert_eq!(
        told(&found),
        [
            ("collections/a/c.yaml", FindingCode::DuplicateId, Some(3)),
            ("collections/a/c.yaml", FindingCode::UnknownKey, Some(5)),
        ]
    );
    for one in &found {
        apply_fix(root, &one.path, one.fix.as_ref().unwrap()).unwrap();
    }
    assert_eq!(lint(root, None), []);
    let text = fs::read_to_string(root.join("collections/a/c.yaml")).unwrap();
    assert!(text.starts_with("# kept comment\n"), "{text}");
    assert!(
        text.contains("url: u") && !text.contains("value: b"),
        "{text}"
    );
}

#[test]
fn problems_point_at_their_own_line_and_not_at_text_that_looks_alike() {
    let dir = workspace();
    let root = dir.path();
    put(
        root,
        "collections/a/b.yaml",
        "kind: request\nid: r1\nname: B\n",
    );
    put(
        root,
        "collections/a/c.yaml",
        "kind: request\nname: \"paid: x\"\nid: r1\nheaders:\n- name: \"x-header: a\"\n  value: b\nheader: 1\n",
    );
    put(
        root,
        "environments/e.yaml",
        "name: key\nid: e1\nvariables:\n- name: host\n  value: key.test\n- name: key\n- name: key\n- name: 'pw'\n  secret: true\n  value: leak\n",
    );
    assert_eq!(
        told(&lint(root, None)),
        [
            ("collections/a/c.yaml", FindingCode::DuplicateId, Some(3)),
            ("collections/a/c.yaml", FindingCode::UnknownKey, Some(7)),
            (
                "environments/e.yaml",
                FindingCode::DuplicateVariable,
                Some(7)
            ),
            ("environments/e.yaml", FindingCode::SecretInFile, Some(8)),
        ]
    );
}

#[test]
fn references_to_things_that_are_gone() {
    let dir = workspace();
    let root = dir.path();
    put(
        root,
        "collections/a/b.yaml",
        "kind: request\nid: r1\nname: B\nlink:\n  to: gone\n  own: []\nurl: \"{{$response('Đăng nhập')}}\"\nbody:\n  type: file\n  file: data.csv\nheaders:\n- name: k\n  value: \"{{vault:Khóa}}\"\n",
    );
    put(
        root,
        "environments/e.yaml",
        "name: E\nid: e1\nextends: missing\n",
    );
    put(
        root,
        "environments/f.yaml",
        "name: F\nid: e2\nvariables:\n- name: a\n- name: a\n- name: pw\n  secret: true\n  value: leak\n",
    );
    let found = lint(root, Some(&["other".to_owned()]));
    let codes: Vec<(&str, FindingCode)> = found
        .iter()
        .map(|one| (one.path.as_str(), one.code))
        .collect();
    assert_eq!(
        codes
            .iter()
            .filter(|(path, _)| *path == "collections/a/b.yaml")
            .count(),
        4,
        "{found:#?}"
    );
    assert!(codes.contains(&("environments/e.yaml", FindingCode::MissingReference)));
    assert!(codes.contains(&("environments/f.yaml", FindingCode::DuplicateVariable)));
    assert!(codes.contains(&("environments/f.yaml", FindingCode::SecretInFile)));
    assert!(found.iter().all(|one| !one.message.contains("leak\n")));
    // Once everything mentioned exists, nothing is left.
    put(root, "data.csv", "a\n");
    put(
        root,
        "collections/a/login.yaml",
        "kind: request\nid: gone\nname: Đăng nhập\n",
    );
    let found = lint(root, Some(&["Khóa".to_owned()]));
    assert!(
        found.iter().all(|one| one.path != "collections/a/b.yaml"),
        "{found:#?}"
    );
}

#[test]
fn a_websocket_file_is_checked_but_is_not_a_request() {
    let dir = workspace();
    let root = dir.path();
    put(
        root,
        "collections/a/price.yaml",
        "kind: websocket\nid: w1\nname: Prices\nurl: \"wss://x/{{$response('Prices')}}\"\nheader: 1\nauth:\n  type: loginRequest\n  request: gone\n",
    );
    put(
        root,
        "collections/a/track.yaml",
        "kind: request\nid: r1\nname: Follow\nlink:\n  to: w1\n  own: []\n",
    );
    let found = lint(root, None);
    assert_eq!(
        told(&found),
        [
            (
                "collections/a/price.yaml",
                FindingCode::MissingReference,
                Some(4)
            ),
            ("collections/a/price.yaml", FindingCode::UnknownKey, Some(5)),
            (
                "collections/a/price.yaml",
                FindingCode::MissingReference,
                Some(8)
            ),
            (
                "collections/a/track.yaml",
                FindingCode::MissingReference,
                Some(5)
            ),
        ],
        "{found:#?}"
    );
}

#[test]
fn a_check_against_an_example_that_is_gone_is_pointed_at() {
    let dir = workspace();
    let root = dir.path();
    let rows = "checks:\n- check: example\n  path: Found\n- check: example\n  path: Lost\n- check: json\n  path: $.a\n  is: exists\n";
    let examples = "examples:\n- id: v\n  name: Found\n  response:\n    status: 200\n";
    let head = "kind: request\nid: r1\nname: Lost\nurl: u\n";
    put(
        root,
        "collections/a/view.yaml",
        &format!("{head}{rows}{examples}"),
    );
    // The examples of a request following an original may be on the original.
    put(
        root,
        "collections/a/track.yaml",
        &format!("kind: request\nid: r2\nname: Follow\nlink:\n  to: r1\n  own: [scripts]\n{rows}"),
    );
    let found = lint(root, None);
    assert_eq!(
        told(&found),
        [(
            "collections/a/view.yaml",
            FindingCode::MissingReference,
            Some(9)
        )],
        "{found:#?}"
    );
    assert!(found[0].message.contains("Lost"), "{found:#?}");
}

#[test]
fn names_other_systems_cannot_use_and_copies_made_by_sync_tools() {
    let dir = workspace();
    let root = dir.path();
    put(
        root,
        "collections/a/con.yaml",
        "kind: request\nid: r1\nname: Con\n",
    );
    put(
        root,
        "collections/a/order.yaml",
        "kind: request\nid: r2\nname: Order\n",
    );
    put(
        root,
        "collections/a/order 2.yaml",
        "kind: request\nid: r3\nname: Order\n",
    );
    put(
        root,
        "environments/test (An's conflicted copy).yaml",
        "name: T\n",
    );
    let found = lint(root, None);
    assert_eq!(
        told(&found),
        [
            ("collections/a/con.yaml", FindingCode::BadFileName, None),
            ("collections/a/order 2.yaml", FindingCode::SyncCopy, None),
            (
                "environments/test (An's conflicted copy).yaml",
                FindingCode::SyncCopy,
                None
            ),
        ]
    );
    assert_eq!(
        found[0].fix,
        Some(Fix::Rename {
            to: "con-2.yaml".into()
        })
    );
    apply_fix(root, &found[0].path, found[0].fix.as_ref().unwrap()).unwrap();
    assert!(root.join("collections/a/con-2.yaml").is_file());
}

#[test]
fn a_copied_id_is_blamed_on_the_file_with_the_longer_name() {
    let dir = workspace();
    let root = dir.path();
    for name in ["more 2", "more"] {
        put(
            root,
            &format!("collections/a/{name}.yaml"),
            "kind: request\nid: r1\nname: B\n",
        );
    }
    let fixable: Vec<_> = lint(root, None)
        .into_iter()
        .filter(|one| one.code == FindingCode::DuplicateId)
        .map(|one| one.path)
        .collect();
    assert_eq!(fixable, ["collections/a/more 2.yaml"]);
    // The loaded tree has to give the ID to the very file the checker treats as the original.
    let mut workspace = Workspace::open(root).unwrap();
    assert!(workspace.get("r1").unwrap().path.ends_with("a/more.yaml"));
    // Once the duplicate is gone, the other file takes back its own ID at once, without reopening.
    fs::remove_file(root.join("collections/a/more.yaml")).unwrap();
    workspace.reload().unwrap();
    assert!(workspace.get("r1").unwrap().path.ends_with("a/more 2.yaml"));
}

#[test]
fn a_mock_is_checked_like_any_other_file() {
    let dir = workspace();
    let root = dir.path();
    put(
        root,
        "collections/a/b.yaml",
        "kind: request\nid: r1\nname: B\nexamples:\n- id: x1\n  name: Yes\n",
    );
    put(root, "environments/test.yaml", "id: e1\nname: Test\n");
    put(
        root,
        "mocks/good/mock.yaml",
        "kind: mock\nid: m1\nname: Good\ncollection: c1\nenvironment: e1\nport: 4500\nscenarios:\n- name: a\n  pins:\n    r1: x1\n",
    );
    assert_eq!(lint(root, None), []);
    put(
        root,
        "mocks/bad/mock.yaml",
        "kind: mock\nid: m2\nname: Bad\ncollection: gone\nenvironment: c1\nport: 4500\nwrong: 1\naddress:\n  environment: away\n  name: baseUrl\nscenarios:\n- name: a\n  pins:\n    r1: x9\n    r9: x1\n",
    );
    let found = lint(root, None);
    let at = "mocks/bad/mock.yaml";
    assert_eq!(
        told(&found),
        [
            (at, FindingCode::MissingReference, Some(4)),
            (at, FindingCode::MissingReference, Some(5)),
            (at, FindingCode::UnknownKey, Some(7)),
            (at, FindingCode::MissingReference, Some(9)),
            (at, FindingCode::MissingReference, Some(14)),
            (at, FindingCode::MissingReference, Some(15)),
        ]
    );
}

#[test]
fn a_dataset_is_checked_like_any_other_file() {
    let dir = workspace();
    let root = dir.path();
    put(root, "datasets/files/customers.csv", "id,name\n1,An\n");
    // A YAML data file is not an item.
    put(root, "datasets/files/notes.yaml", "- 1\n");
    put(
        root,
        "datasets/customers.yaml",
        "kind: dataset\nid: d1\nname: Customers\nsources:\n- id: s1\n  name: users\n  path: datasets/files/customers.csv\nviews:\n- id: v1\n  name: all\n  query: SELECT * FROM users\n",
    );
    put(
        root,
        "collections/a/collection.yaml",
        "kind: collection\nid: c1\nname: A\nruns:\n- name: Nightly\n  rows:\n    dataset: d1\n    view: v1\n",
    );
    assert_eq!(lint(root, Some(&[])), []);

    put(
        root,
        "datasets/bad.yaml",
        "kind: dataset\nid: d2\nname: Bad\nwrong: 1\nsources:\n- id: s1\n  name: users\n  path: datasets/files/gone.csv\nviews:\n- id: v1\n  name: all\n  query: SELECT 1\n  source: away\n",
    );
    put(
        root,
        "datasets/twice.yaml",
        "kind: dataset\nid: d3\nname: Twice\nsources:\n- id: s1\n  name: users\n- id: s2\n  name: Users\n",
    );
    put(
        root,
        "collections/a/collection.yaml",
        "kind: collection\nid: c1\nname: A\nruns:\n- name: Nightly\n  rows:\n    dataset: d9\n    view: v1\n",
    );
    let found = lint(root, None);
    assert_eq!(
        told(&found),
        [
            (
                "collections/a/collection.yaml",
                FindingCode::MissingReference,
                Some(7)
            ),
            ("datasets/bad.yaml", FindingCode::UnknownKey, Some(4)),
            ("datasets/bad.yaml", FindingCode::MissingReference, Some(8)),
            ("datasets/bad.yaml", FindingCode::MissingReference, Some(13)),
            ("datasets/twice.yaml", FindingCode::Broken, None),
        ]
    );
}

#[test]
fn a_data_file_is_never_renamed_behind_the_back_of_its_dataset() {
    let dir = workspace();
    put(dir.path(), "datasets/files/aux.csv", "a\n1\n");
    let found = lint(dir.path(), None);
    assert_eq!(
        told(&found),
        [("datasets/files/aux.csv", FindingCode::BadFileName, None)]
    );
    assert_eq!(found[0].fix, None);
}

#[test]
fn a_grpc_definition_pointing_at_lost_files_is_told() {
    let dir = workspace();
    let root = dir.path();
    put(root, "proto/shop.proto", "syntax = \"proto3\";\n");
    put(
        root,
        "collections/a/collection.yaml",
        "id: a\nname: A\ngrpc:\n  definition:\n    files:\n    - proto\n    - proto/gone.proto\n",
    );
    put(
        root,
        "collections/a/group/folder.yaml",
        "id: f\nname: Group\ngrpc:\n  definition:\n    reflection: true\n    files:\n    - proto/unused.proto\n",
    );
    put(
        root,
        "collections/a/order.yaml",
        "kind: grpc\nid: g1\nname: Order\nurl: localhost:1\nheader: 1\ndefinition:\n  files:\n  - proto/shop.proto\n  - https://a.test/x.proto\n  - \"{{where}}/y.proto\"\n  importPaths:\n  - vendor\nauth:\n  type: loginRequest\n  request: gone\n",
    );
    let found = lint(root, None);
    assert_eq!(
        told(&found),
        [
            (
                "collections/a/collection.yaml",
                FindingCode::MissingReference,
                Some(7)
            ),
            ("collections/a/order.yaml", FindingCode::UnknownKey, Some(5)),
            (
                "collections/a/order.yaml",
                FindingCode::MissingReference,
                Some(12)
            ),
            (
                "collections/a/order.yaml",
                FindingCode::MissingReference,
                Some(15)
            ),
        ],
        "{found:#?}"
    );
}
