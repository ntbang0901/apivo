use std::sync::Arc;

use super::*;
use crate::data::{Store, epoch};

fn store(dir: &std::path::Path) -> Store {
    Store::open(dir, Clock::default(), Box::new(|_| {})).unwrap()
}

async fn days(store: &Store) -> i64 {
    store
        .readers
        .read(|db| Ok(db.query_row("SELECT count(*) FROM day", [], |r| r.get(0))?))
        .await
        .unwrap()
}

fn add_day(tx: &Tx, day: i64) -> Result<(), Trouble> {
    tx.db
        .execute("INSERT INTO day (day, seq) VALUES (?1, 0)", [day])?;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failing_or_panicking_job_loses_only_its_own_writes() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(store(dir.path()));
    let (go, wait) = std::sync::mpsc::channel::<()>();
    // Hold the writer so the next three jobs end up in one batch.
    let holding = {
        let store = store.clone();
        tokio::spawn(async move {
            store
                .writer
                .run(move |_| {
                    wait.recv().unwrap_or_default();
                    Ok(())
                })
                .await
        })
    };
    tokio::time::sleep(Duration::from_millis(50)).await;
    let job = |day: i64, how: &'static str| {
        let store = store.clone();
        tokio::spawn(async move {
            store
                .writer
                .run(move |tx| {
                    add_day(tx, day)?;
                    match how {
                        "panic" => panic!("broken"),
                        "fail" => Err(Trouble::invalid("no")),
                        _ => Ok(()),
                    }
                })
                .await
        })
    };
    let jobs = [job(1, "ok"), job(2, "panic"), job(3, "fail"), job(4, "ok")];
    tokio::time::sleep(Duration::from_millis(100)).await;
    go.send(()).unwrap();
    holding.await.unwrap().unwrap();
    let mut done = vec![];
    for job in jobs {
        done.push(job.await.unwrap().is_ok());
    }
    assert_eq!(done, [true, false, false, true]);
    assert_eq!(days(&store).await, 2);
}

#[tokio::test]
async fn a_full_disk_fails_the_write_and_the_next_one_still_works() {
    let dir = tempfile::tempdir().unwrap();
    let store = store(dir.path());
    let limit = |pages: i64| {
        store.writer.run(move |tx| {
            tx.db
                .query_row(&format!("PRAGMA max_page_count = {pages}"), [], |r| {
                    r.get::<_, i64>(0)
                })?;
            Ok(())
        })
    };
    limit(1).await.unwrap();
    let big = store
        .writer
        .run(|tx| {
            tx.blobs.put(tx, &vec![b'x'; 60_000])?;
            add_day(tx, 1)
        })
        .await;
    assert!(big.is_err());
    assert_eq!(days(&store).await, 0);
    limit(1_000_000).await.unwrap();
    store.writer.run(|tx| add_day(tx, 2)).await.unwrap();
    assert_eq!(days(&store).await, 1);
}

#[tokio::test]
async fn a_disk_that_stops_taking_writes_is_reported_and_the_server_lives() {
    let dir = tempfile::tempdir().unwrap();
    let store = store(dir.path());
    store
        .writer
        .run(|tx| Ok(tx.db.pragma_update(None, "query_only", true)?))
        .await
        .unwrap();
    for day in 1..3 {
        let error = store
            .writer
            .run(move |tx| add_day(tx, day))
            .await
            .unwrap_err();
        assert!(error.to_string().contains("readonly"), "{error}");
    }
    assert_eq!(days(&store).await, 0);
}

#[tokio::test]
async fn a_new_epoch_moves_the_sequence_far_ahead() {
    let dir = tempfile::tempdir().unwrap();
    let store = store(dir.path());
    store.new_epoch().await.unwrap();
    store.new_epoch().await.unwrap();
    let chain = store.readers.read(epoch::chain).await.unwrap();
    assert_eq!(chain.len(), 2);
    assert_eq!((chain[0].seq, chain[1].seq), (0, epoch::JUMP));
    assert_eq!(
        store.readers.read(epoch::seq).await.unwrap(),
        2 * epoch::JUMP
    );
}
