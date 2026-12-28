use std::fs;

use tempfile::TempDir;

use super::{system::THUNDER, *};

/// A fake machine: a temporary home directory with configuration under `config`.
fn machine() -> (TempDir, System) {
    let home = tempfile::tempdir().unwrap();
    let system = System {
        home: home.path().to_owned(),
        config: vec![home.path().join("config")],
    };
    (home, system)
}

fn put(home: &TempDir, path: &str, text: &str) {
    let path = home.path().join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

#[test]
fn asking_where_to_look_reads_nothing() {
    let (home, system) = machine();
    put(&home, "config/Insomnia/insomnia.Workspace.db", "");
    let found = search(&system, OtherApp::Insomnia, false);
    assert_eq!(found.searched[0], "~/config/Insomnia");
    assert!(found.places.is_empty());
    let editors = search(&system, OtherApp::ThunderClient, false).searched;
    assert_eq!(editors.len(), 4);
    assert!(editors[3].starts_with("~/config/Cursor/User/globalStorage/"));
}

#[test]
fn insomnia_is_found_with_its_live_requests_counted() {
    let (home, system) = machine();
    assert!(search(&system, OtherApp::Insomnia, true).places.is_empty());
    put(&home, "config/Insomnia/insomnia.Workspace.db", "{}");
    put(
        &home,
        "config/Insomnia/insomnia.Request.db",
        "{\"_id\":\"a\"}\n{\"_id\":\"a\"}\n{\"_id\":\"b\"}\n{\"$$deleted\":true,\"_id\":\"b\"}\nhỏng\n",
    );
    let places = search(&system, OtherApp::Insomnia, true).places;
    assert_eq!(places[0].shown, "~/config/Insomnia");
    assert!(places[0].path.ends_with("insomnia.Workspace.db"));
    assert_eq!(places[0].requests, Some(1));
    assert!(places[0].modified.is_some());
}

#[test]
fn thunder_client_is_found_in_every_editor() {
    let (home, system) = machine();
    put(
        &home,
        &format!("config/Code/{THUNDER}/thunderclient.json"),
        r#"[{"_id":"1"},{"_id":"2"}]"#,
    );
    put(
        &home,
        &format!("config/Cursor/{THUNDER}/collections/tc_col_a.json"),
        r#"{"requests":[{"_id":"1"}]}"#,
    );
    let found = search(&system, OtherApp::ThunderClient, true);
    let counts: Vec<_> = found.places.iter().map(|place| place.requests).collect();
    assert_eq!(counts, [Some(2), Some(1)]);
}

#[test]
fn thunder_client_is_found_where_the_editor_settings_moved_it() {
    let (home, system) = machine();
    let moved = home.path().join("chỗ khác");
    let settings = format!(
        "{{\n  // \"thunder-client.customLocation\": \"/đã bỏ\",\n  \"editor.tabSize\": 2,\n  \
         \"thunder-client.customLocation\": {},\n}}",
        serde_json::json!(moved)
    );
    put(&home, "config/Code/User/settings.json", &settings);
    assert!(
        search(&system, OtherApp::ThunderClient, true)
            .places
            .is_empty()
    );
    put(
        &home,
        "chỗ khác/thunder-tests/collections/tc_col_a.json",
        r#"{"requests":[{"_id":"1"}]}"#,
    );
    let places = search(&system, OtherApp::ThunderClient, true).places;
    assert_eq!(places.len(), 1);
    assert_eq!(places[0].shown, "~/chỗ khác/thunder-tests");
    assert_eq!(places[0].requests, Some(1));
}

#[test]
fn bruno_collections_come_from_what_the_app_remembers() {
    let (home, system) = machine();
    put(&home, "du-an/kho/bruno.json", "{}");
    put(&home, "du-an/kho/a.bru", "");
    put(&home, "du-an/kho/folder.bru", "");
    put(&home, "du-an/kho/sâu/b.bru", "");
    put(&home, "du-an/kho/environments/e.bru", "");
    put(
        &home,
        "ws/workspace.yml",
        "collections:\n  - name: Mở\n    path: ../du-an/mo\n",
    );
    put(&home, "du-an/mo/opencollection.yml", "");
    let preferences = serde_json::json!({
        "lastOpenedCollections": [home.path().join("du-an/kho"), home.path().join("đã xóa")],
        "workspaces": { "lastOpenedWorkspaces": [home.path().join("ws")] },
    });
    put(
        &home,
        "config/bruno/preferences.json",
        &preferences.to_string(),
    );
    let places = search(&system, OtherApp::Bruno, true).places;
    let rows: Vec<_> = places
        .iter()
        .map(|place| (place.shown.ends_with("kho"), place.requests))
        .collect();
    assert_eq!(rows, [(true, Some(2)), (false, Some(0))]);
}
