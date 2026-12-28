use std::time::Duration;

use s1post_wire::Question;

use super::*;
use crate::data::clean::{Keep, clean};

const KEEP: Keep = Keep {
    history: 90,
    audit: 180,
};

async fn count(world: &World, sql: &'static str) -> i64 {
    world
        .store
        .readers
        .read(move |db| Ok(db.query_row(sql, [], |r| r.get(0))?))
        .await
        .unwrap()
}

#[tokio::test]
async fn old_deletions_are_forgotten_but_not_what_is_still_needed() {
    let world = World::new().await;
    let a = world.editor("a").await;
    let mut big = new_item("r1", "request", Some("c1"));
    big.content
        .as_mut()
        .unwrap()
        .insert("x".into(), "y".repeat(70_000).into());
    let made = world
        .push(
            &a,
            vec![
                new_item("c1", "collection", None),
                big,
                new_item("r2", "request", Some("c1")),
                new_item("r3", "request", Some("c1")),
            ],
        )
        .await;
    let question = Question {
        id: "q".into(),
        item: "r2".into(),
        fields: vec![],
        mine: content("request", "a"),
        theirs: content("request", "b"),
        seq: 0,
        settled: false,
        on: 0,
    };
    let pinned = revs(&made[3]).0;
    world
        .store
        .writer
        .run(move |tx| {
            tx.db.execute(
                "INSERT INTO version_pin (workspace, seq, why) VALUES ('w-1', ?1, 'fork')",
                [pinned],
            )?;
            Ok(())
        })
        .await
        .unwrap();
    let deletes = (1..4)
        .map(|n| delete(&format!("r{n}"), "request", revs(&made[n])))
        .collect();
    world.push_with(&a, deletes, vec![question]).await;

    world.clock.advance(Duration::from_secs(89 * 24 * 60 * 60));
    clean(&world.store, KEEP).await.unwrap();
    assert_eq!(count(&world, "SELECT count(*) FROM item").await, 4);

    world.clock.advance(Duration::from_secs(2 * 24 * 60 * 60));
    clean(&world.store, KEEP).await.unwrap();
    // r1 and r3 are forgotten, r2 still has an open question; r3's pinned version is intact.
    assert_eq!(count(&world, "SELECT count(*) FROM item").await, 2);
    assert_eq!(
        count(
            &world,
            "SELECT count(*) FROM item_version WHERE item = 'r3'"
        )
        .await,
        1
    );
    assert_eq!(
        count(
            &world,
            "SELECT count(*) FROM item_version WHERE item = 'r1'"
        )
        .await,
        0
    );
    assert_eq!(count(&world, "SELECT count(*) FROM push").await, 0);
    assert!(count(&world, "SELECT floor FROM meta").await > 0);
    // Nothing refers to r1's large content any more, so the file goes too.
    let files = std::fs::read_dir(world.dir.path().join("blobs"))
        .unwrap()
        .map(|d| d.unwrap().path())
        .filter(|d| !d.ends_with("tmp"))
        .flat_map(|d| std::fs::read_dir(d).unwrap())
        .count();
    assert_eq!(files, 0);
}

#[tokio::test]
async fn a_backup_in_progress_keeps_every_file() {
    let world = World::new().await;
    let a = world.editor("a").await;
    let mut big = new_item("c1", "collection", None);
    big.content
        .as_mut()
        .unwrap()
        .insert("x".into(), "y".repeat(70_000).into());
    let made = world.push(&a, vec![big]).await;
    world
        .push(&a, vec![delete("c1", "collection", revs(&made[0]))])
        .await;
    let held = std::fs::File::create(world.dir.path().join("backup.lock")).unwrap();
    held.lock().unwrap();
    world.clock.advance(Duration::from_secs(91 * 24 * 60 * 60));
    clean(&world.store, KEEP).await.unwrap();
    assert!(count(&world, "SELECT count(*) FROM blob").await > 0);
    drop(held);
    clean(&world.store, KEEP).await.unwrap();
    assert_eq!(count(&world, "SELECT count(*) FROM blob").await, 0);
}

#[tokio::test]
async fn a_removed_workspace_is_gone_for_good_after_the_keeping_time() {
    let world = World::new().await;
    let a = world.editor("a").await;
    world
        .push(&a, vec![new_item("c1", "collection", None)])
        .await;
    world
        .store
        .writer
        .run(|tx| {
            tx.db
                .execute("UPDATE workspace SET removed_at = ?1", [tx.now])?;
            Ok(())
        })
        .await
        .unwrap();
    world.clock.advance(Duration::from_secs(91 * 24 * 60 * 60));
    clean(&world.store, KEEP).await.unwrap();
    for table in ["workspace", "item", "item_version", "push"] {
        let sql = Box::leak(format!("SELECT count(*) FROM {table}").into_boxed_str());
        assert_eq!(count(&world, sql).await, 0, "{table}");
    }
}

#[tokio::test]
async fn a_deletion_is_kept_for_the_whole_time_the_owner_asked() {
    let keep = Keep { history: 1, ..KEEP };
    let world = World::new().await;
    let a = world.editor("a").await;
    let made = world
        .push(&a, vec![new_item("c1", "collection", None)])
        .await;
    world
        .push(&a, vec![delete("c1", "collection", revs(&made[0]))])
        .await;
    // Past midnight it is another day, but not yet a full day old.
    let to_midnight = crate::clock::DAY - world.clock.now() % crate::clock::DAY;
    world
        .clock
        .advance(Duration::from_millis(to_midnight as u64));
    clean(&world.store, keep).await.unwrap();
    assert_eq!(count(&world, "SELECT count(*) FROM item").await, 1);
    world.clock.advance(Duration::from_secs(2 * 24 * 60 * 60));
    clean(&world.store, keep).await.unwrap();
    assert_eq!(count(&world, "SELECT count(*) FROM item").await, 0);
}

/// Writes as if `root` had just received an attached file.
async fn attach(world: &World, hash: &'static str, root: &'static str) {
    world
        .store
        .writer
        .run(move |tx| {
            tx.db.execute(
                "INSERT INTO blob (hash, size, data, at) VALUES (?1, 1, x'00', ?2)",
                rusqlite::params![hash, tx.now],
            )?;
            tx.db.execute(
                "INSERT INTO blob_use (hash, workspace, root, team, owner, at)
                 VALUES (?1, 'w-1', ?2, 't1', 'a', ?3)",
                rusqlite::params![hash, root, tx.now],
            )?;
            Ok(())
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn files_of_a_forgotten_collection_go_with_it_unless_it_was_inside_another() {
    let world = World::new().await;
    let a = world.editor("a").await;
    let made = world
        .push(
            &a,
            vec![
                new_item("c1", "collection", None),
                new_item("c2", "folder", None),
                new_item("c3", "collection", None),
                new_item("r1", "request", Some("c2")),
            ],
        )
        .await;
    attach(&world, "left-behind", "c1").await;
    attach(&world, "con-dung", "c2").await;
    let place = |n: usize| revs(&made[n]).1;
    // c2 moves into c3, its r1 moves out to sit directly under c3, then c1 and c2 are deleted.
    let moved = world
        .push(
            &a,
            vec![
                move_to("c2", "folder", place(1), Some("c3")),
                move_to("r1", "request", place(3), Some("c3")),
            ],
        )
        .await;
    let deletes = vec![
        delete("c1", "collection", revs(&made[0])),
        delete("c2", "folder", revs(&moved[0])),
    ];
    for outcome in world.push(&a, deletes).await {
        revs(&outcome);
    }
    world.clock.advance(Duration::from_secs(92 * 24 * 60 * 60));
    clean(&world.store, KEEP).await.unwrap();
    assert_eq!(count(&world, "SELECT count(*) FROM item").await, 2);
    let left = count(
        &world,
        "SELECT count(*) FROM blob_use WHERE hash = 'con-dung' AND root = 'c3'",
    );
    assert_eq!(left.await, 1);
    let gone = "SELECT count(*) FROM blob WHERE hash = 'left-behind'";
    assert_eq!(count(&world, gone).await, 0);
}

#[tokio::test]
async fn half_written_files_are_swept_even_beside_something_that_is_not_ours() {
    let world = World::new().await;
    let blobs = world.dir.path().join("blobs");
    std::fs::write(blobs.join(".DS_Store"), "x").unwrap();
    std::fs::create_dir_all(blobs.join("ab")).unwrap();
    let old = std::time::SystemTime::now() - Duration::from_secs(2 * 24 * 60 * 60);
    let names = [blobs.join("ab/abcd"), blobs.join("tmp/unfinished")];
    for name in &names {
        let file = std::fs::File::create(name).unwrap();
        file.set_modified(old).unwrap();
    }
    let fresh = blobs.join("tmp/in-progress");
    std::fs::write(&fresh, "x").unwrap();
    clean(&world.store, KEEP).await.unwrap();
    assert!(names.iter().all(|name| !name.exists()));
    assert!(fresh.exists());
}
