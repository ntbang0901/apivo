//! Who may push what, and who hears what.

use s1post_wire::{News, Outcome, Page, Pull};

use super::*;

async fn seeded(world: &World) -> Person {
    let a = world.editor("owner").await;
    let made = world
        .push(
            &a,
            vec![
                new_item("c1", "collection", None),
                new_item("f1", "folder", Some("c1")),
                new_item("r1", "request", Some("f1")),
                new_item("c2", "collection", None),
                new_item("r2", "request", Some("c2")),
            ],
        )
        .await;
    made.iter().for_each(|o| {
        revs(o);
    });
    a
}

async fn rev_of(world: &World, who: &Person, id: &str) -> (i64, i64) {
    let page = world.everything(who).await;
    let item = page.items.iter().find(|n| n.id == id).unwrap();
    let item = item.item.as_ref().unwrap();
    (item.content_rev, item.place_rev)
}

fn ids(page: &Page) -> Vec<(&str, bool)> {
    page.items
        .iter()
        .map(|News { id, item }| (id.as_str(), item.is_some()))
        .collect()
}

#[tokio::test]
async fn pushes_are_checked_item_by_item() {
    let world = World::new().await;
    let owner = seeded(&world).await;
    let (c1, _) = rev_of(&world, &owner, "r1").await;
    let viewer = world.person("xem", &[("workspace", "", "viewer")]).await;
    let reading = world
        .person_limited("may", &[("workspace", "", "editor")], r#"{"acts":"read"}"#)
        .await;
    let change = edit("r1", "request", c1, "changed");
    for who in [&viewer, &reading] {
        assert_eq!(
            world.push(who, vec![change.clone()]).await,
            [Outcome::Denied]
        );
    }
    // Can only edit c1: cannot pull r2 over, cannot push r1 into c2, cannot create a collection.
    let giang = world.person("giang", &[("root", "c1", "editor")]).await;
    let (r2_content, r2_place) = rev_of(&world, &owner, "r2").await;
    let (_, r1_place) = rev_of(&world, &owner, "r1").await;
    let grab = s1post_wire::Op {
        base_content: Some(r2_content),
        base_place: Some(r2_place),
        ..new_item("r2", "request", Some("c1"))
    };
    let refused = world
        .push(
            &giang,
            vec![
                grab,
                move_to("r1", "request", r1_place, Some("c2")),
                new_item("c3", "collection", None),
            ],
        )
        .await;
    assert_eq!(
        refused,
        [Outcome::Taken, Outcome::ParentGone, Outcome::Denied]
    );
    revs(&world.push(&giang, vec![change]).await[0]);
}

#[tokio::test]
async fn deleting_a_collection_reaches_someone_who_only_had_that_collection() {
    let world = World::new().await;
    let owner = world.editor("owner").await;
    let made = world
        .push(&owner, vec![new_item("c1", "collection", None)])
        .await;
    let guest = world.person("guest", &[("root", "c1", "viewer")]).await;
    let before = world.everything(&guest).await;
    assert_eq!(ids(&before), [("c1", true)]);
    revs(
        &world
            .push(&owner, vec![delete("c1", "collection", revs(&made[0]))])
            .await[0],
    );
    let after = world
        .pull_page(
            &guest,
            Pull {
                epoch: world.epoch().await,
                view: view(&world, &guest).await,
                after: before.next,
                limit: None,
                began: None,
            },
        )
        .await
        .unwrap();
    assert!(after.items[0].item.as_ref().unwrap().deleted);
}

async fn view(world: &World, who: &Person) -> String {
    let hash = token_hash(&who.token);
    world
        .store
        .readers
        .read(move |db| {
            let access = Access {
                db,
                now: s1post_local::now(),
            };
            Ok(access.view(&access.identify(&hash)?, WS))
        })
        .await
        .unwrap()
}

#[tokio::test]
async fn a_folder_moved_out_of_sight_leaves_only_its_ids() {
    let world = World::new().await;
    let owner = seeded(&world).await;
    let guest = world.person("guest", &[("root", "c1", "viewer")]).await;
    let seen = world.everything(&guest).await;
    let (_, f1_place) = rev_of(&world, &owner, "f1").await;
    revs(
        &world
            .push(&owner, vec![move_to("f1", "folder", f1_place, Some("c2"))])
            .await[0],
    );
    let (r1, _) = rev_of(&world, &owner, "r1").await;
    world
        .push(
            &owner,
            vec![edit("r1", "request", r1, "text that must not be seen")],
        )
        .await;
    let asked = Pull {
        epoch: world.epoch().await,
        view: view(&world, &guest).await,
        after: seen.next,
        limit: None,
        began: None,
    };
    let page = world.pull_page(&guest, asked).await.unwrap();
    assert_eq!(ids(&page), [("f1", false), ("r1", false)]);
    assert!(
        !serde_json::to_string(&page)
            .unwrap()
            .contains("text that must not be seen")
    );
    // Moved back, the full content arrives again.
    let (_, f1_place) = rev_of(&world, &owner, "f1").await;
    world
        .push(&owner, vec![move_to("f1", "folder", f1_place, Some("c1"))])
        .await;
    let back = world.everything(&guest).await;
    assert_eq!(ids(&back), [("c1", true), ("f1", true), ("r1", true)]);
}

#[tokio::test]
async fn a_right_that_changes_between_pages_starts_the_pull_over() {
    let world = World::new().await;
    seeded(&world).await;
    let guest = world.person("guest", &[("root", "c1", "viewer")]).await;
    let asked = Pull {
        epoch: world.epoch().await,
        view: view(&world, &guest).await,
        after: 0,
        limit: Some(1),
        began: None,
    };
    let first = world.pull_page(&guest, asked.clone()).await.unwrap();
    assert!(first.more);
    let account = guest.account.clone();
    world
        .store
        .writer
        .run(move |tx| {
            tx.db.execute(
                "INSERT INTO role_grant (holder, scope, place, root, role, owner, at)
                 VALUES (?1, 'root', 'w-1', 'c2', 'viewer', ?1, 0)",
                [account],
            )?;
            Ok(())
        })
        .await
        .unwrap();
    let next = Pull {
        after: first.next,
        ..asked
    };
    match world.pull_page(&guest, next).await {
        Err(Trouble::Api(error)) => assert_eq!(error.code, s1post_wire::ErrorCode::Resync),
        other => panic!("{:?}", other.map(|p| p.next)),
    }
}

#[tokio::test]
async fn someone_with_no_part_in_the_workspace_cannot_enter() {
    let world = World::new().await;
    seeded(&world).await;
    let la = world.person("la", &[]).await;
    let asked = Pull {
        epoch: world.epoch().await,
        view: String::new(),
        after: 0,
        limit: None,
        began: None,
    };
    match world.pull_page(&la, asked).await {
        Err(Trouble::Api(error)) => assert_eq!(error.code, s1post_wire::ErrorCode::NotFound),
        other => panic!("{:?}", other.map(|p| p.next)),
    }
}

#[tokio::test]
async fn a_collection_put_inside_another_makes_its_own_members_start_over() {
    let world = World::new().await;
    let owner = seeded(&world).await;
    world
        .push(&owner, vec![new_item("c3", "collection", None)])
        .await;
    // Still has rights on c3, so can still enter the workspace after c1 is gone.
    let roles = [("root", "c1", "editor"), ("root", "c3", "viewer")];
    let giang = world.person("giang", &roles).await;
    let mut asked = Pull {
        epoch: world.epoch().await,
        view: String::new(),
        after: 0,
        limit: None,
        began: None,
    };
    let seen = world.everything(&giang).await;
    let Err(Trouble::Api(first)) = world.pull_page(&giang, asked.clone()).await else {
        panic!("a machine without a permission mark must be told to pull again");
    };
    asked.view = first.detail.unwrap()["view"].as_str().unwrap().into();
    asked.after = seen.next;
    world.pull_page(&giang, asked.clone()).await.unwrap();

    let (_, place) = rev_of(&world, &owner, "c1").await;
    revs(
        &world
            .push(&owner, vec![move_to("c1", "collection", place, Some("c2"))])
            .await[0],
    );
    let Err(Trouble::Api(after)) = world.pull_page(&giang, asked).await else {
        panic!("once the rights on c1 are gone it must pull again");
    };
    assert_eq!(after.code, s1post_wire::ErrorCode::Resync);
}
