//! Backups of a server, from the app: seen, made, downloaded and copied here every day.

use std::{path::Path, time::Duration};

use apivo_server::{ops::check, testing::TestServer};
use serde_json::{Value, json};

use crate::{support::Bench, sync::sign_in};

async fn signed() -> (TestServer, Bench, String) {
    let server = TestServer::start().await;
    let owner = Bench::new().await;
    let id = sign_in(&owner, &server, &server.owner).await;
    (server, owner, id)
}

async fn confirm(bench: &Bench, id: &str, password: &str) {
    let params = json!({ "server": id, "password": password });
    bench.call("remote.confirm", params).await;
}

fn files(folder: &Path) -> Vec<String> {
    let mut found: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .map(|file| file.unwrap().file_name().into_string().unwrap())
        .collect();
    found.sort();
    found
}

/// Turns the daily copies on and waits for the first one.
async fn keep(bench: &Bench, id: &str, folder: &Path, count: u32) -> Value {
    let params = json!({ "server": id, "folder": folder, "keep": count });
    bench.call("remote.keepBackupCopies", params).await;
    copy_now(bench, id).await
}

async fn copy_now(bench: &Bench, id: &str) -> Value {
    bench
        .call("remote.copyBackupNow", json!({ "server": id }))
        .await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_copy_of_the_server_is_kept_here_until_the_key_is_taken_away() {
    let (server, owner, id) = signed().await;
    let folder = tempfile::tempdir().unwrap();
    let asked = json!({ "server": id, "folder": folder.path(), "keep": 1 });
    let refused = owner.fails("remote.keepBackupCopies", asked).await;
    assert_eq!(refused.detail.unwrap()["remote"], "confirm");
    confirm(&owner, &id, &server.owner.password).await;

    // The server has made none yet, so one is asked for.
    let kept = keep(&owner, &id, folder.path(), 1).await;
    assert_eq!(kept["stopped"], false, "{kept}");
    assert!(kept["error"].is_null(), "{kept}");
    assert!(kept["doneAt"].is_number());
    let first = kept["file"].as_str().unwrap().to_owned();
    assert_eq!(files(folder.path()), std::slice::from_ref(&first));
    check::check(&folder.path().join(&first), Some(&server.recovery)).unwrap();
    let again = copy_now(&owner, &id).await;
    assert_eq!(again["file"], first.as_str());
    assert_eq!(files(folder.path()), std::slice::from_ref(&first));

    let params = json!({ "server": id, "team": false });
    let keys = owner.call("remote.keys", params).await;
    assert_eq!(keys.as_array().unwrap().len(), 1);
    assert!(
        keys[0]["name"].as_str().unwrap().starts_with("Backups to "),
        "{keys}"
    );
    assert_eq!(keys[0]["limits"]["acts"], "backup");

    // Only the newest is kept, and only files written here are removed.
    std::fs::write(folder.path().join("notes.txt"), "mine").unwrap();
    server.clock.advance(Duration::from_secs(2 * 3600));
    let made = owner.call("remote.backUp", json!({ "server": id })).await;
    let next = copy_now(&owner, &id).await;
    assert_eq!(next["file"], made["name"], "{next}");
    let name = made["name"].as_str().unwrap().to_owned();
    assert_eq!(files(folder.path()), [name, "notes.txt".to_owned()]);

    confirm(&owner, &id, &server.owner.password).await;
    let params = json!({ "server": id, "ids": [keys[0]["id"]], "all": false, "confirm": "" });
    owner.call("remote.revokeKeys", params).await;
    let stopped = copy_now(&owner, &id).await;
    assert_eq!(stopped["stopped"], true, "{stopped}");
    let why = stopped["error"].as_str().unwrap();
    assert!(why.contains("no longer takes the key"), "{why}");

    let kept = keep(&owner, &id, folder.path(), 3).await;
    assert_eq!(kept["stopped"], false, "{kept}");
    assert!(kept["error"].is_null(), "{kept}");

    let gone = owner
        .call("remote.stopBackupCopies", json!({ "server": id }))
        .await;
    assert_eq!(gone["revoked"], true);
    let params = json!({ "server": id });
    assert!(owner.call("remote.backupCopies", params).await.is_null());
    assert_eq!(files(folder.path()).len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_of_the_same_name_is_left_alone_and_copied_beside_only_once() {
    let (server, owner, id) = signed().await;
    let folder = tempfile::tempdir().unwrap();
    let made = owner.call("remote.backUp", json!({ "server": id })).await;
    let name = made["name"].as_str().unwrap();
    let again = owner.fails("remote.backUp", json!({ "server": id })).await;
    assert!(again.message.contains("one backup an hour"), "{again:?}");
    std::fs::write(folder.path().join(name), "someone else's").unwrap();
    confirm(&owner, &id, &server.owner.password).await;
    keep(&owner, &id, folder.path(), 7).await;
    for _ in 0..3 {
        copy_now(&owner, &id).await;
    }
    let beside = name.replace(".apivobackup", "-2.apivobackup");
    assert_eq!(files(folder.path()), [beside, name.to_owned()]);
    let kept = std::fs::read(folder.path().join(name)).unwrap();
    assert_eq!(kept, b"someone else's");
}

fn holds(folder: &Path, wanted: &str) -> bool {
    std::fs::read_dir(folder).unwrap().flatten().any(|entry| {
        let path = entry.path();
        if path.is_dir() {
            return holds(&path, wanted);
        }
        let bytes = std::fs::read(&path).unwrap_or_default();
        bytes
            .windows(wanted.len())
            .any(|some| some == wanted.as_bytes())
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn the_key_of_the_copies_is_readable_nowhere() {
    // How the token of every key of a server starts.
    const KEY: &str = "s1k_";
    let (server, owner, id) = signed().await;
    let folder = tempfile::tempdir().unwrap();
    confirm(&owner, &id, &server.owner.password).await;
    let kept = keep(&owner, &id, folder.path(), 7).await;
    assert!(kept["file"].is_string(), "{kept}");
    let keys = owner
        .call("remote.keys", json!({ "server": id, "team": false }))
        .await;
    for said in [&kept, &keys] {
        assert!(!said.to_string().contains(KEY), "{said}");
    }
    let log = server.log().join("\n");
    for secret in [KEY, &server.owner.password, &server.recovery] {
        for place in [
            owner.data_dir(),
            server.data().to_owned(),
            folder.path().into(),
        ] {
            assert!(!holds(&place, secret), "in {}", place.display());
        }
        assert!(!log.contains(secret));
    }
    // The search does find what is there.
    assert!(holds(&owner.data_dir(), folder.path().to_str().unwrap()));
}

#[tokio::test(flavor = "multi_thread")]
async fn signing_out_ends_the_copies_and_says_so() {
    let (server, owner, id) = signed().await;
    let folder = tempfile::tempdir().unwrap();
    confirm(&owner, &id, &server.owner.password).await;
    keep(&owner, &id, folder.path(), 7).await;
    owner.call("remote.signOut", json!({ "server": id })).await;
    let params = json!({ "server": id });
    let copies = owner.call("remote.backupCopies", params).await;
    assert_eq!(copies["stopped"], true, "{copies}");
    assert!(copies["error"].as_str().unwrap().contains("signed out"));
    let again = sign_in(&owner, &server, &server.owner).await;
    assert_eq!(again, id);
    let keys = owner
        .call("remote.keys", json!({ "server": id, "team": false }))
        .await;
    assert!(keys[0]["revokedAt"].is_number(), "{keys}");
}

/// Anyone can answer with a server's ID, and the key fetches everything the team has.
#[tokio::test(flavor = "multi_thread")]
async fn the_key_of_the_copies_does_not_follow_a_server_that_changed() {
    let (mut server, owner, id) = signed().await;
    let folder = tempfile::tempdir().unwrap();
    confirm(&owner, &id, &server.owner.password).await;
    let kept = keep(&owner, &id, folder.path(), 7).await;
    assert_eq!(kept["stopped"], false, "{kept}");
    let file = folder.path().join(kept["file"].as_str().unwrap());
    // Without the recovery code it comes back with another certificate, but still takes the key.
    let pin = server.pin.clone();
    server.lose_and_restore(&file, None, false).await.unwrap();
    assert_ne!(server.pin, pin);

    assert_eq!(sign_in(&owner, &server, &server.owner).await, id);
    let copies = copy_now(&owner, &id).await;
    assert_eq!(copies["stopped"], true, "{copies}");
    let why = copies["error"].as_str().unwrap();
    assert!(why.contains("changed its address"), "{why}");

    confirm(&owner, &id, &server.owner.password).await;
    let kept = keep(&owner, &id, folder.path(), 7).await;
    assert_eq!(kept["stopped"], false, "{kept}");
    assert!(kept["error"].is_null(), "{kept}");
}

#[tokio::test(flavor = "multi_thread")]
async fn one_backup_is_downloaded_where_asked_and_the_retention_is_changed() {
    let (server, owner, id) = signed().await;
    let folder = tempfile::tempdir().unwrap();
    let target = folder.path().join("server.apivobackup");
    let asked = json!({ "server": id, "path": target });
    confirm(&owner, &id, &server.owner.password).await;
    let got = owner.call("remote.downloadBackup", asked.clone()).await;
    assert_eq!(
        got["bytes"].as_u64().unwrap(),
        std::fs::metadata(&target).unwrap().len()
    );
    check::check(&target, Some(&server.recovery)).unwrap();
    assert_eq!(files(folder.path()), ["server.apivobackup"]);

    let status = owner.call("remote.upkeep", json!({ "server": id })).await;
    assert_eq!(status["backups"]["files"].as_array().unwrap().len(), 1);
    assert!(status["backups"]["leftAt"].is_number(), "{status}");

    let params = json!({ "server": id, "history": 30, "dryRun": true });
    let would = owner.call("remote.setUpkeepSettings", params).await;
    assert!(would["wouldForget"]["versions"].is_number(), "{would}");
    assert_eq!(would["history"]["from"], "default");
    let params = json!({ "server": id, "history": 30 });
    owner.call("remote.setUpkeepSettings", params).await;
    let params = json!({ "server": id });
    let now = owner.call("remote.upkeepSettings", params).await;
    assert_eq!(now["history"], json!({ "days": 30, "from": "app" }));
}
