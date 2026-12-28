use s1post_wire::{At, Epoch, Pull, shared_until};

use super::*;
use crate::data::clean::{Keep, clean};

const KEEP: Keep = Keep {
    history: 90,
    audit: 180,
};

fn days(n: u64) -> std::time::Duration {
    std::time::Duration::from_secs(n * 24 * 60 * 60)
}

#[tokio::test]
async fn a_new_machine_gets_an_old_workspace_in_three_pages() {
    let world = World::new().await;
    let a = world.editor("a").await;
    let mut ops = vec![new_item("c1", "collection", None)];
    ops.extend((0..1199).map(|n| new_item(&format!("r{n}"), "request", Some("c1"))));
    for chunk in ops.chunks(500) {
        world.push(&a, chunk.to_vec()).await.iter().for_each(|o| {
            revs(o);
        });
    }
    // An old deletion so the cleanup mark passes every item's number.
    let page = world.everything(&a).await;
    let last = page.items.last().unwrap().item.as_ref().unwrap();
    let gone = delete(&last.id, "request", (last.content_rev, last.place_rev));
    world.push(&a, vec![gone]).await;
    for _ in 0..3 {
        world.clock.advance(days(91));
        clean(&world.store, KEEP).await.unwrap();
    }
    let mut asked = Pull {
        epoch: world.epoch().await,
        view: String::new(),
        after: 0,
        limit: Some(500),
        began: None,
    };
    let resync = |error: Result<s1post_wire::Page, Trouble>| match error {
        Err(Trouble::Api(error)) => {
            let detail = error.detail.unwrap();
            (
                detail["view"].as_str().unwrap().to_owned(),
                detail["seq"].as_i64().unwrap(),
            )
        }
        other => panic!("{:?}", other.map(|p| p.next)),
    };
    let (view, seq) = resync(world.pull_page(&a, asked.clone()).await);
    (asked.view, asked.began) = (view, Some(seq));
    let (mut pages, mut got) = (0, 0);
    loop {
        let page = world.pull_page(&a, asked.clone()).await.unwrap();
        pages += 1;
        got += page.items.len();
        asked.after = page.next;
        // Cleanup running between two pages of a pull from the start must not make it begin again.
        clean(&world.store, KEEP).await.unwrap();
        if !page.more {
            break;
        }
    }
    assert_eq!((pages, got), (3, 1199));
}

#[tokio::test]
async fn cleaning_between_pages_of_an_ordinary_pull_asks_to_start_over_once() {
    let world = World::new().await;
    let a = world.editor("a").await;
    let made = world
        .push(
            &a,
            vec![
                new_item("c1", "collection", None),
                new_item("c2", "collection", None),
            ],
        )
        .await;
    world
        .push(&a, vec![delete("c2", "collection", revs(&made[1]))])
        .await;
    let view = match world
        .pull_page(
            &a,
            Pull {
                epoch: world.epoch().await,
                view: String::new(),
                after: 0,
                limit: None,
                began: None,
            },
        )
        .await
    {
        Err(Trouble::Api(error)) => error.detail.unwrap()["view"].as_str().unwrap().to_owned(),
        other => panic!("{:?}", other.map(|p| p.next)),
    };
    let asked = Pull {
        epoch: world.epoch().await,
        view,
        after: 0,
        limit: Some(1),
        began: None,
    };
    let first = world.pull_page(&a, asked.clone()).await.unwrap();
    world.clock.advance(days(91));
    clean(&world.store, KEEP).await.unwrap();
    let next = Pull {
        after: first.next,
        ..asked
    };
    assert!(world.pull_page(&a, next).await.is_err());
    assert_eq!(world.everything(&a).await.items.len(), 1);
}

#[tokio::test]
async fn a_restored_server_is_noticed_and_tells_what_it_still_has() {
    let world = World::new().await;
    let a = world.editor("a").await;
    let made = world
        .push(&a, vec![new_item("c1", "collection", None)])
        .await;
    let (base, _) = revs(&made[0]);
    let old = world.dir.path().join("cu.db");
    world.copy_to(&old);
    let newer = world
        .push(&a, vec![edit("c1", "collection", base, "new version")])
        .await;
    let (seen, _) = revs(&newer[0]);
    let client: Vec<Epoch> = world
        .store
        .readers
        .read(crate::data::epoch::chain)
        .await
        .unwrap();
    let stale_epoch = world.epoch().await;

    let world = world.restart(Some(&old)).await;
    let asked = Pull {
        epoch: stale_epoch,
        view: String::new(),
        after: 0,
        limit: None,
        began: None,
    };
    match world.pull_page(&a, asked).await {
        Err(Trouble::Api(error)) => assert_eq!(error.code, s1post_wire::ErrorCode::Forked),
        other => panic!("{:?}", other.map(|p| p.next)),
    }
    let server = world
        .store
        .readers
        .read(crate::data::epoch::chain)
        .await
        .unwrap();
    let shared = shared_until(&server, &client);
    assert!(base <= shared && shared < seen, "{base} {shared} {seen}");
    let at = At {
        epoch: world.epoch().await,
        seq: shared,
        ids: vec!["c1".into(), "missing".into()],
    };
    let news = world.read(&a, move |r| r.at(&at)).await.unwrap();
    assert_eq!(news[0].item.as_ref().unwrap().content_rev, base);
    assert!(news[1].item.is_none());
}

#[tokio::test]
async fn old_versions_are_listed_and_read() {
    let world = World::new().await;
    let a = world.editor("a").await;
    let made = world
        .push(&a, vec![new_item("c1", "collection", None)])
        .await;
    let (base, place) = revs(&made[0]);
    world
        .push(&a, vec![edit("c1", "collection", base, "two")])
        .await;
    let mut moved = move_to("c1", "collection", place, None);
    moved.place.as_mut().unwrap().order = 9;
    revs(&world.push(&a, vec![moved]).await[0]);
    let versions = world
        .read(&a, |r| r.versions("c1", None, None))
        .await
        .unwrap();
    let changed: Vec<bool> = versions.iter().map(|v| v.content_changed).collect();
    assert_eq!(changed, [false, true, true]);
    let first = versions[2].seq;
    let version = world
        .read(&a, move |r| r.version("c1", first))
        .await
        .unwrap();
    assert_eq!(version.content["name"], "c1");
    let older = world
        .read(&a, move |r| r.versions("c1", Some(first), None))
        .await
        .unwrap();
    assert!(older.is_empty());
}

#[tokio::test]
async fn ten_thousand_items_are_pushed_and_pulled() {
    let world = World::new().await;
    let a = world.editor("a").await;
    let mut ops = vec![new_item("c1", "collection", None)];
    ops.extend((0..9999).map(|n| new_item(&format!("r{n}"), "request", Some("c1"))));
    let start = std::time::Instant::now();
    for chunk in ops.chunks(500) {
        world.push(&a, chunk.to_vec()).await;
    }
    let pushed = start.elapsed();
    let start = std::time::Instant::now();
    let page = world.everything(&a).await;
    println!("push 10,000: {pushed:?}, pull all: {:?}", start.elapsed());
    assert_eq!(page.items.len(), 10_000);
}

#[tokio::test]
async fn versions_hidden_from_the_reader_do_not_end_the_list_early() {
    let world = World::new().await;
    let a = world.editor("a").await;
    let made = world
        .push(
            &a,
            vec![
                new_item("c1", "collection", None),
                new_item("c2", "collection", None),
                new_item("r1", "request", Some("c1")),
            ],
        )
        .await;
    let (_, place) = revs(&made[2]);
    let mut place = revs(
        &world
            .push(&a, vec![move_to("r1", "request", place, Some("c2"))])
            .await[0],
    )
    .1;
    for n in 0..3 {
        let mut again = move_to("r1", "request", place, Some("c2"));
        again.place.as_mut().unwrap().order = n + 5;
        place = revs(&world.push(&a, vec![again]).await[0]).1;
    }
    world
        .push(&a, vec![move_to("r1", "request", place, Some("c1"))])
        .await;
    let reader = world.person("doc", &[("root", "c1", "viewer")]).await;
    let page = world
        .read(&reader, |r| r.versions("r1", None, Some(2)))
        .await
        .unwrap();
    assert_eq!(page.len(), 2);
}

#[tokio::test]
async fn many_large_questions_come_in_several_pages() {
    let world = World::new().await;
    let a = world.editor("a").await;
    world
        .push(&a, vec![new_item("c1", "collection", None)])
        .await;
    for n in 0..5 {
        let mut long = content("collection", "long");
        long.insert("x".into(), "y".repeat(3 << 20).into());
        let question = Question {
            id: format!("q{n}"),
            item: "c1".into(),
            fields: vec![],
            mine: long,
            theirs: content("collection", "other"),
            seq: 0,
            settled: false,
            on: 0,
        };
        world.push_with(&a, vec![], vec![question]).await;
    }
    let view = world
        .read(&a, |r| {
            r.pull(&Pull {
                epoch: epoch::current(r.db)?,
                view: String::new(),
                after: 0,
                limit: None,
                began: None,
            })
        })
        .await
        .unwrap_err();
    let Trouble::Api(view) = view else {
        panic!("{view}")
    };
    let mut asked = Pull {
        epoch: world.epoch().await,
        view: view.detail.unwrap()["view"].as_str().unwrap().into(),
        after: 0,
        limit: None,
        began: None,
    };
    let mut sizes = vec![];
    loop {
        let page = world.pull_page(&a, asked.clone()).await.unwrap();
        sizes.push(page.questions.len());
        assert!(page.next > asked.after);
        asked.after = page.next;
        if !page.more {
            break;
        }
    }
    assert_eq!(sizes, [2, 2, 1]);
}
