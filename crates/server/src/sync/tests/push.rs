use s1post_wire::{Asked, Outcome, Push, Question};

use super::*;

#[tokio::test(flavor = "multi_thread")]
async fn the_second_machine_to_change_the_same_thing_gets_stale() {
    let world = World::new().await;
    let (a, b) = (world.editor("a").await, world.editor("b").await);
    let made = world
        .push(
            &a,
            vec![
                new_item("c1", "collection", None),
                new_item("r1", "request", Some("c1")),
            ],
        )
        .await;
    let (base, _) = revs(&made[1]);
    let first = world
        .push(&a, vec![edit("r1", "request", base, "a's version")])
        .await;
    revs(&first[0]);
    let second = world
        .push(
            &b,
            vec![
                edit("r1", "request", base, "b's version"),
                new_item("r2", "request", Some("c1")),
            ],
        )
        .await;
    assert_eq!(second[0], Outcome::Stale);
    revs(&second[1]);
    let page = world.everything(&b).await;
    let r1 = page.items.iter().find(|n| n.id == "r1").unwrap();
    let r1 = r1.item.as_ref().unwrap();
    assert_eq!(r1.content["name"], "a's version");
    assert_eq!(r1.by, "a");
}

#[tokio::test]
async fn an_atomic_pack_goes_in_whole_or_not_at_all() {
    let world = World::new().await;
    let a = world.editor("a").await;
    let push = Push {
        id: "p1".into(),
        epoch: world.epoch().await,
        atomic: true,
        ops: vec![
            new_item("c1", "collection", None),
            new_item("r1", "request", Some("missing")),
        ],
        questions: vec![],
    };
    let answer = world.send(&a, push).await.unwrap();
    assert_eq!(answer.ops, [Outcome::Skipped, Outcome::ParentGone]);
    assert!(world.everything(&a).await.items.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pack_sent_again_gets_the_same_answer_and_writes_nothing() {
    let world = World::new().await;
    let a = world.editor("a").await;
    let push = Push {
        id: "goi-1".into(),
        epoch: world.epoch().await,
        atomic: false,
        ops: vec![new_item("c1", "collection", None)],
        questions: vec![],
    };
    let (one, two) = tokio::join!(world.send(&a, push.clone()), world.send(&a, push.clone()));
    let answer = one.unwrap();
    assert_eq!(two.unwrap(), answer);
    let world = world.restart(None).await;
    // The epoch changed, so the old pack must be sent with the new epoch to hear its answer again.
    let again = Push {
        epoch: world.epoch().await,
        ..push
    };
    assert_eq!(world.send(&a, again).await.unwrap(), answer);
    let versions: i64 = world
        .store
        .readers
        .read(|db| Ok(db.query_row("SELECT count(*) FROM item_version", [], |r| r.get(0))?))
        .await
        .unwrap();
    assert_eq!(versions, 1);
}

#[tokio::test]
async fn a_secret_value_is_refused_and_never_written() {
    let world = World::new().await;
    let a = world.editor("a").await;
    let mut op = new_item("e1", "environment", None);
    let secret = "real-password-never-stored".repeat(3000);
    op.content = json!({"kind": "environment", "variables": [{"name": "k", "secret": true, "value": secret}]})
        .as_object()
        .cloned();
    assert_eq!(world.push(&a, vec![op]).await, [Outcome::Invalid]);
    let blobs: i64 = world
        .store
        .readers
        .read(|db| Ok(db.query_row("SELECT count(*) FROM blob", [], |r| r.get(0))?))
        .await
        .unwrap();
    assert_eq!(blobs, 0);
}

#[tokio::test]
async fn large_content_is_kept_in_a_file_and_read_back() {
    let world = World::new().await;
    let a = world.editor("a").await;
    let mut op = new_item("c1", "collection", None);
    let long = "Đ🚀".repeat(30_000);
    op.content
        .as_mut()
        .unwrap()
        .insert("description".into(), long.clone().into());
    world.push(&a, vec![op]).await;
    let files: Vec<_> = std::fs::read_dir(world.dir.path().join("blobs"))
        .unwrap()
        .filter(|d| d.as_ref().unwrap().file_name() != "tmp")
        .collect();
    assert_eq!(files.len(), 1);
    let page = world.everything(&a).await;
    assert_eq!(
        page.items[0].item.as_ref().unwrap().content["description"],
        long
    );
}

fn question(settled: bool, on: i64) -> Question {
    Question {
        id: "q1".into(),
        item: "r1".into(),
        fields: vec!["name".into()],
        mine: content("request", "mine"),
        theirs: content("request", "theirs"),
        seq: 0,
        settled,
        on,
    }
}

#[tokio::test]
async fn questions_reach_everyone_and_are_answered_on_the_right_version() {
    let world = World::new().await;
    let (a, b) = (world.editor("a").await, world.editor("b").await);
    let made = world
        .push(
            &a,
            vec![
                new_item("c1", "collection", None),
                new_item("r1", "request", Some("c1")),
            ],
        )
        .await;
    let (base, _) = revs(&made[1]);
    let asked = world.push_with(&a, vec![], vec![question(false, 0)]).await;
    assert_eq!(asked.questions, [Asked::Done]);
    assert_eq!(world.everything(&b).await.questions.len(), 1);
    // Answering on content that is already old leaves the question open.
    let late = world
        .push_with(&b, vec![], vec![question(true, base - 1)])
        .await;
    assert_eq!(late.questions, [Asked::Open]);
    let answered = world
        .push_with(&b, vec![], vec![question(true, base)])
        .await;
    assert_eq!(answered.questions, [Asked::Done]);
    assert!(world.everything(&a).await.questions[0].settled);
}

#[tokio::test]
async fn a_question_waits_for_its_content_and_viewers_may_not_ask() {
    let world = World::new().await;
    let a = world.editor("a").await;
    let viewer = world.person("xem", &[("workspace", "", "viewer")]).await;
    let made = world
        .push(
            &a,
            vec![
                new_item("c1", "collection", None),
                new_item("r1", "request", Some("c1")),
            ],
        )
        .await;
    let (base, _) = revs(&made[1]);
    let stale = vec![edit("r1", "request", base - 1, "must not go in")];
    let answer = world.push_with(&a, stale, vec![question(false, 0)]).await;
    assert_eq!(answer.questions, [Asked::Later]);
    let answer = world
        .push_with(&viewer, vec![], vec![question(false, 0)])
        .await;
    assert_eq!(answer.questions, [Asked::Refused]);
}

#[tokio::test]
async fn a_question_is_answered_only_through_the_item_it_belongs_to() {
    let world = World::new().await;
    let a = world.editor("a").await;
    let made = world
        .push(
            &a,
            vec![
                new_item("c1", "collection", None),
                new_item("r1", "request", Some("c1")),
                new_item("c2", "collection", None),
            ],
        )
        .await;
    let (other, _) = revs(&made[2]);
    world.push_with(&a, vec![], vec![question(false, 0)]).await;
    // This person can only edit c2, yet sends an answer carrying the ID of r1's question.
    let outsider = world.person("outsider", &[("root", "c2", "editor")]).await;
    let borrowed = Question {
        item: "c2".into(),
        ..question(true, other)
    };
    let answer = world.push_with(&outsider, vec![], vec![borrowed]).await;
    assert_eq!(answer.questions, [Asked::Refused]);
    assert!(!world.everything(&a).await.questions[0].settled);
}

#[tokio::test]
async fn a_pack_that_only_moves_does_not_bring_back_the_old_kind() {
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
    let (content_rev, place_rev) = revs(&made[2]);
    revs(
        &world
            .push(
                &a,
                vec![edit("r1", "websocket", content_rev, "change kind")],
            )
            .await[0],
    );
    // This machine has not heard of the change of kind and only pulls another collection.
    revs(
        &world
            .push(&a, vec![move_to("r1", "request", place_rev, Some("c2"))])
            .await[0],
    );
    let page = world.everything(&a).await;
    let moved = page.items.iter().find(|news| news.id == "r1").unwrap();
    assert_eq!(moved.item.as_ref().unwrap().kind, "websocket");
}
