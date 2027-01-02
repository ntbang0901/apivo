//! Backups taken while the server is busy.

use std::{
    fs,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use apivo_server::{
    data::clean::{Keep, clean},
    ops::{backup, check},
    testing::TestServer,
};

use crate::support::{push, request_op};

#[tokio::test(flavor = "multi_thread")]
async fn a_backup_taken_while_four_machines_push_is_sound() {
    let server = Arc::new(TestServer::start().await);
    let ops = vec![request_op("c1", None, "Busy")];
    assert_eq!(push(&server, &server.owner, ops).await.0, 200);
    let stop = Arc::new(AtomicBool::new(false));
    let machines: Vec<_> = (0..4)
        .map(|machine| {
            let (server, stop) = (server.clone(), stop.clone());
            tokio::spawn(async move {
                for n in 0.. {
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    let id = format!("r{machine}-{n}");
                    let ops = vec![request_op(&id, Some("c1"), &id)];
                    assert_eq!(push(&server, &server.owner, ops).await.0, 200);
                }
            })
        })
        .collect();
    tokio::time::sleep(Duration::from_millis(200)).await;
    let away = tempfile::tempdir().unwrap();
    for round in 0..3 {
        let file = away.path().join(format!("{round}.apivobackup"));
        let (data, to) = (server.data().to_owned(), file.clone());
        let now = server.clock.now();
        tokio::task::spawn_blocking(move || backup::make(&data, &to, now).unwrap())
            .await
            .unwrap();
        check::check(&file, None).unwrap();
    }
    stop.store(true, Ordering::Relaxed);
    for machine in machines {
        machine.await.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_cleanup_removes_no_file_while_a_backup_is_copying() {
    let server = TestServer::start().await;
    // The cleanup the server does when it starts would remove the file itself once the clock moves.
    let turn = backup::Turn::take(server.data(), Duration::from_secs(10)).unwrap();
    // A stored file nothing refers to any more, old enough to be removed.
    let blobs = server.app().store.blobs.clone();
    let hash = server
        .write(move |tx| blobs.put(tx, &vec![7; 100_000]))
        .await;
    let file = server.data().join("blobs").join(&hash[..2]).join(&hash);
    server.clock.advance(Duration::from_secs(3 * 24 * 3600));
    let keep = Keep {
        history: 1,
        audit: 1,
    };
    clean(&server.app().store, keep).await.unwrap();
    assert!(fs::exists(&file).unwrap(), "removed during a backup");
    assert!(backup::Turn::take(server.data(), Duration::ZERO).is_err());
    drop(turn);
    clean(&server.app().store, keep).await.unwrap();
    assert!(!fs::exists(&file).unwrap());
}
