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
    // r1 và r3 đã quên, r2 còn câu hỏi mở; bản có ghim của r3 còn nguyên.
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
    // Nội dung lớn của r1 không còn ai nhắc tới thì file cũng đi.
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
