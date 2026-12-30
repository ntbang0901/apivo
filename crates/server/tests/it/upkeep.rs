//! Backups made by themselves, and what happens when the disk fills up.

use std::{fs, path::PathBuf, time::Duration};

use apivo_server::{
    config::Backups,
    ops::{
        disk::{Disk, Space},
        kept::Shelf,
        record::{Failure, Record},
        schedule,
    },
    testing::TestServer,
};
use sha2::{Digest, Sha256};

use crate::support::{confirmed, push, request_op};

const NIGHT: Duration = Duration::from_secs(24 * 3600);

/// A server with automatic backups on. The one it makes on starting is waited for.
async fn nightly() -> TestServer {
    let server = TestServer::start_with(|config| config.backup = Backups::default(), false).await;
    for _ in 0..200 {
        if !backups(&server).is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(backups(&server).len(), 1, "one is made at the first start");
    server
}

fn folder(server: &TestServer) -> PathBuf {
    server.data().join("backups")
}

fn backups(server: &TestServer) -> Vec<String> {
    let shelf = Shelf::new(folder(server), &server.app().server_id);
    shelf.list().into_iter().map(|one| one.name).collect()
}

async fn stored_file(server: &TestServer) -> PathBuf {
    let ops = vec![request_op("c1", None, "Files")];
    assert_eq!(push(server, &server.owner, ops).await.0, 200);
    let bytes = vec![5; 100_000];
    let hash: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let path = format!("/api/v1/workspaces/w-1/blobs/{hash}?item=c1");
    assert_eq!(server.owner.send("PUT", &path, bytes).await.status, 200);
    server.data().join("blobs").join(&hash[..2]).join(&hash)
}

#[tokio::test(flavor = "multi_thread")]
async fn after_forty_nights_seven_daily_and_four_weekly_backups_are_left() {
    let server = nightly().await;
    for _ in 0..40 {
        server.clock.advance(NIGHT);
        schedule::tick(server.app()).await.unwrap();
    }
    assert_eq!(backups(&server).len(), 11);
    // Nothing more to do until the next night.
    schedule::tick(server.app()).await.unwrap();
    assert_eq!(backups(&server).len(), 11);
    let record = Record::read(server.data());
    assert!(record.failure.is_none());
    assert!(record.tried.values().all(|one| one.sound) && !record.tried.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn two_servers_keep_their_backups_apart_in_one_folder() {
    let shared = tempfile::tempdir().unwrap();
    let start = || {
        TestServer::start_with(
            |config| {
                config.backup = Backups {
                    dir: Some(shared.path().to_owned()),
                    ..Backups::default()
                }
            },
            false,
        )
    };
    let (one, other) = (start().await, start().await);
    // Left by the other server, which is in the middle of a backup.
    let half = shared.path().join(".apivo-backup-of-another");
    fs::create_dir(&half).unwrap();
    for _ in 0..40 {
        for server in [&one, &other] {
            server.clock.advance(NIGHT);
            schedule::tick(server.app()).await.unwrap();
        }
    }
    assert!(half.exists(), "work of another server was removed");
    fs::remove_dir(&half).unwrap();
    assert_eq!(fs::read_dir(shared.path()).unwrap().count(), 22);
    let (_, status) = one.owner.get("/server/status").await;
    assert_eq!(status["backups"]["files"].as_array().unwrap().len(), 11);
}

#[tokio::test(flavor = "multi_thread")]
async fn backups_go_on_after_the_clock_was_wrong_for_a_while() {
    let server = nightly().await;
    let shelf = Shelf::new(folder(&server), &server.app().server_id);
    let now = server.clock.now();
    for n in 1..9 {
        let name = shelf.name_at(now + n * 400 * 24 * 3600 * 1000);
        fs::write(shelf.folder.join(name), "").unwrap();
    }
    let mut record = Record::read(server.data());
    record.failure = Some(Failure {
        at: now + 400 * 24 * 3600 * 1000,
        message: "said by a clock that was wrong".into(),
    });
    record.write(server.data()).unwrap();
    for n in 1..4 {
        // Due whatever the hour of the day the test runs at.
        server.clock.advance(Duration::from_secs(27 * 3600));
        schedule::tick(server.app()).await.unwrap();
        assert_eq!(backups(&server).len(), 9 + n);
    }
    assert!(Record::read(server.data()).failure.is_none());
    let owner = confirmed(&server.owner).await;
    let newest = owner.send("GET", "/api/v1/server/backup", vec![]).await;
    assert_eq!(newest.status, 200);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_night_that_fails_removes_nothing_and_is_reported_until_one_succeeds() {
    let server = nightly().await;
    let stored = stored_file(&server).await;
    for _ in 0..9 {
        server.clock.advance(NIGHT);
        schedule::tick(server.app()).await.unwrap();
    }
    let before = backups(&server);
    let bytes = fs::read(&stored).unwrap();
    fs::remove_file(&stored).unwrap();
    server.clock.advance(NIGHT);
    let error = schedule::tick(server.app()).await.unwrap_err().to_string();
    assert!(error.contains("missing"), "{error}");
    assert_eq!(backups(&server), before);
    assert!(Record::read(server.data()).failure.is_some());

    fs::write(&stored, bytes).unwrap();
    server.clock.advance(NIGHT);
    schedule::tick(server.app()).await.unwrap();
    assert!(Record::read(server.data()).failure.is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_full_disk_stops_backups_and_files_but_not_sync() {
    let mut server = TestServer::start().await;
    stored_file(&server).await;
    server.disk = Disk::answering(|_| {
        Some(Space {
            free: 100 << 20,
            total: 100 << 30,
        })
    });
    server.restart().await;
    let ops = vec![request_op("r1", Some("c1"), "Still syncs")];
    assert_eq!(push(&server, &server.owner, ops).await.0, 200);
    let bytes = b"one more".to_vec();
    let hash: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let path = format!("/api/v1/workspaces/w-1/blobs/{hash}?item=c1");
    let reply = server.owner.send("PUT", &path, bytes).await;
    assert_eq!(reply.status, 413);
    let said = reply.json()["error"]["message"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(said.contains("almost full"), "{said}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_full_disk_makes_no_backup_and_leaves_no_half_file() {
    let mut server =
        TestServer::start_with(|config| config.backup = Backups::default(), false).await;
    server.stop().await;
    let _ = fs::remove_dir_all(folder(&server));
    let _ = fs::remove_file(server.data().join("backup-record.json"));
    server.disk = Disk::answering(|_| Some(Space { free: 0, total: 1 }));
    server.restart().await;
    let error = schedule::tick(server.app()).await;
    assert!(Record::read(server.data()).failure.is_some(), "{error:?}");
    assert!(backups(&server).is_empty());
    let left = fs::read_dir(folder(&server)).map_or(0, |entries| entries.count());
    assert_eq!(left, 0);
}
