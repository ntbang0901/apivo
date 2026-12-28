//! Rules that random sequences rarely reach, written as individual scenarios. At the end of the
//! file, a test switches rules off one at a time to make sure every rule is watched.

use std::collections::BTreeSet;

use s1post_store::Content;
use s1post_sync::{Call, Step};
use s1post_wire::{Asked, Op, Push, Question};
use serde_json::{Value, json};

use crate::{
    break_rule,
    mem::{Mem, User, canonical},
    server::{Can, Reply, Server},
    sim::{Client, Net, Setup, one},
};

type Machine = Client<Mem>;

struct Team {
    server: Server,
    an: Machine,
    binh: Machine,
}

const COLLECTION: &str = "c-1";
const FIRST: &str = "r-1";
const SECOND: &str = "r-2";

fn request(name: &str, url: &str) -> Content {
    canonical(json!({ "kind": "request", "name": name, "url": url }))
}

fn sync(client: &mut Machine, server: &mut Server) {
    for _ in 0..60 {
        client.step(server, Net::Fine).unwrap();
        if client.quiet {
            return;
        }
    }
    panic!("{} never settled", client.name);
}

impl Team {
    /// Two machines in step on a collection with two requests.
    fn new() -> Self {
        let mut team = Self {
            server: Server::new(),
            an: Client::new("an", Mem::new(), 500, 500),
            binh: Client::new("binh", Mem::new(), 500, 500),
        };
        let collection = canonical(json!({ "kind": "collection", "name": "Books" }));
        team.an.disk.create(COLLECTION, None, 0, &collection);
        team.an.disk.create(
            FIRST,
            Some(COLLECTION),
            0,
            &request("One", "https://a.test/1"),
        );
        team.an.disk.create(
            SECOND,
            Some(COLLECTION),
            1,
            &request("Two", "https://a.test/2"),
        );
        team.an();
        team.binh();
        team
    }

    fn an(&mut self) {
        sync(&mut self.an, &mut self.server);
    }

    fn binh(&mut self) {
        sync(&mut self.binh, &mut self.server);
    }

    fn url(client: &mut Machine, id: &str) -> Value {
        client.disk.tree()[id].content["url"].clone()
    }

    fn set_url(client: &mut Machine, id: &str, url: &str) {
        let mut content = client.disk.tree()[id].content.clone();
        content.insert("url".into(), url.into());
        client.disk.edit(id, &content);
    }

    fn on_server(&self, id: &str) -> bool {
        self.server.all().iter().any(|r| r.id == id && !r.deleted)
    }
}

fn open(client: &Machine) -> Vec<Question> {
    let questions = client.engine.state().questions.values();
    let open = questions.filter(|asking| !asking.question.settled);
    open.map(|asking| asking.question.clone()).collect()
}

/// The deleting side sees text identical to the base, but the other side just chose that very version again.
fn an_item_picked_again_survives_its_deletion() {
    let mut team = Team::new();
    Team::set_url(&mut team.binh, FIRST, "https://b.test/x");
    team.binh();
    Team::set_url(&mut team.binh, FIRST, "https://a.test/1");
    team.binh();
    team.an.disk.remove(FIRST);
    team.an();
    team.binh();
    assert_eq!(Team::url(&mut team.binh, FIRST), "https://a.test/1");
    assert!(team.on_server(FIRST));
}

/// Steps until the machine is about to send a pack, without sending it.
fn until_pushing(client: &mut Machine, server: &mut Server) {
    for _ in 0..30 {
        if client.engine.state().outbox.is_some() {
            return;
        }
        client.step(server, Net::Fine).unwrap();
    }
    panic!("{} never built a pack", client.name);
}

/// Both machines edit the URL of `id`; `binh` has not synced yet.
fn clash(team: &mut Team, id: &str) {
    Team::set_url(&mut team.binh, id, "https://binh.test");
    Team::set_url(&mut team.an, id, "https://an.test");
    team.an();
}

/// A question once refused and now accepted no longer exists only on this machine.
fn a_question_refused_once_becomes_shared_when_accepted() {
    let mut team = Team::new();
    team.server.grant("binh", COLLECTION, Can::See);
    team.binh();
    clash(&mut team, FIRST);
    team.binh();
    let question = open(&team.binh)[0].id.clone();
    assert!(
        team.server.questions().is_empty(),
        "with view access a question cannot be recorded"
    );
    // The clash happens again, and the right is given back while the pack is on its way.
    team.binh
        .disk
        .saved
        .questions
        .get_mut(&question)
        .unwrap()
        .unsent = true;
    team.binh.reboot();
    until_pushing(&mut team.binh, &mut team.server);
    team.server.grant("binh", COLLECTION, Can::Write);
    team.binh.step(&mut team.server, Net::Fine).unwrap();
    assert!(!team.binh.engine.state().questions[&question].own);
}

/// Something waiting to be merged that is older than the backup is not asked about again: the server may have cleaned up its mark.
fn a_held_removal_older_than_the_copy_is_not_asked_again() {
    let mut team = Team::new();
    team.binh.disk.spoil(FIRST);
    team.an.disk.remove(FIRST);
    team.an();
    team.binh();
    let copy = team.server.copy();
    Team::set_url(&mut team.an, SECOND, "https://a.test/new");
    team.an();
    team.binh();
    team.server.put_back(&copy);
    let asked = (0..10).find_map(|_| {
        if let Step::Call(Call::At(at)) = team.binh.engine.next_step() {
            return Some(at.ids);
        }
        team.binh.step(&mut team.server, Net::Fine).unwrap();
        None
    });
    assert_eq!(asked, Some(vec![SECOND.to_owned()]));
}

/// Pulling from the start drops the permission mark at once, or rights could change back during the write unnoticed.
fn the_old_view_is_dropped_before_pulling_again() {
    let mut team = Team::new();
    team.server.grant("binh", COLLECTION, Can::See);
    team.binh.step(&mut team.server, Net::Fine).unwrap();
    assert_eq!(team.binh.engine.state().view, "");
}

/// Rights changing while a pack is on its way make the old mark wrong, even when nothing is refused.
fn a_view_that_changed_under_a_push_is_dropped() {
    let mut team = Team::new();
    Team::set_url(&mut team.binh, FIRST, "https://binh.test");
    until_pushing(&mut team.binh, &mut team.server);
    team.server.grant("binh", "other", Can::See);
    team.binh.step(&mut team.server, Net::Fine).unwrap();
    assert_eq!(team.binh.engine.state().view, "");
}

/// A pulled question is stored together with the write intent, before the first file carries the provisional winner.
fn a_pulled_question_is_kept_before_any_file_is_written() {
    let mut team = Team::new();
    Team::set_url(&mut team.an, FIRST, "https://an.test");
    Team::set_url(&mut team.binh, FIRST, "https://binh.test");
    team.binh();
    team.an();
    team.binh.disk.set_fuse(Some(0));
    let crashed = (0..10).any(|_| team.binh.step(&mut team.server, Net::Fine).is_err());
    assert!(crashed);
    assert_eq!(team.binh.disk.saved.questions.len(), 1);
}

/// A question does not go ahead of the content it talks about when the pack is full.
fn a_question_waits_for_the_next_pack() {
    let mut team = Team::new();
    team.binh.engine.pack = 1;
    clash(&mut team, SECOND);
    Team::set_url(&mut team.binh, FIRST, "https://binh.test/before");
    until_pushing(&mut team.binh, &mut team.server);
    let push = team.binh.engine.state().outbox.clone().unwrap();
    assert_eq!((push.ops.len(), push.ops[0].id.as_str()), (1, FIRST));
    assert_eq!(push.questions, []);
}

/// When content cannot go because its parent folder is broken, the question waits too.
fn a_question_waits_for_a_folder_that_cannot_go_yet() {
    let mut team = Team::new();
    clash(&mut team, FIRST);
    let folder = canonical(json!({ "kind": "folder", "name": "New" }));
    team.binh.disk.create("f-1", Some(COLLECTION), 2, &folder);
    team.binh.disk.relocate(FIRST, Some("f-1"), 0);
    team.binh.disk.spoil("f-1");
    team.binh();
    assert_eq!(open(&team.binh).len(), 1);
    assert!(team.server.questions().is_empty());
}

/// A question about content in the same pack does not go in when that content cannot.
fn a_question_waits_for_its_content() {
    let mut team = Team::new();
    let base = team.an.engine.state().base[FIRST].clone();
    let epoch = team.server.chain().last().unwrap().id.clone();
    let mine = request("One", "https://an.test");
    let push = Push {
        id: "old-pack".into(),
        epoch,
        atomic: false,
        ops: vec![Op {
            id: FIRST.into(),
            kind: "request".into(),
            base_content: Some(base.content_rev - 1),
            base_place: None,
            content: Some(mine.clone()),
            place: None,
            delete: false,
        }],
        questions: vec![Question {
            id: "q-1".into(),
            item: FIRST.into(),
            fields: vec!["url".into()],
            mine: mine.clone(),
            theirs: base.content.clone(),
            seq: 0,
            settled: false,
            on: 0,
        }],
    };
    let Reply::Fine(answer) = team.server.push("an", &push) else {
        panic!("the server must answer");
    };
    assert_eq!(answer.questions, [Asked::Later]);
    assert!(team.server.questions().is_empty());
}

/// Stopped while writing: written files take their base as soon as it opens, before the user edits them further.
fn files_written_before_a_crash_are_adopted_at_once() {
    let mut team = Team::new();
    Team::set_url(&mut team.an, FIRST, "https://a.test/first");
    Team::set_url(&mut team.an, SECOND, "https://a.test/second");
    team.an();
    team.binh.disk.set_fuse(Some(1));
    let crashed = (0..10).any(|_| team.binh.step(&mut team.server, Net::Fine).is_err());
    assert!(crashed);
    team.binh.disk.set_fuse(None);
    team.binh.reboot();
    let written: BTreeSet<&str> = ([FIRST, SECOND].into_iter())
        .filter(|id| Team::url(&mut team.binh, id) != format!("https://a.test/{}", &id[2..]))
        .collect();
    let edited = *written.first().expect("one file had been written");
    Team::set_url(&mut team.binh, edited, "https://binh.test/later");
    team.binh();
    assert_eq!(open(&team.binh), [], "asked about its own text");
    team.an();
    assert_eq!(Team::url(&mut team.an, edited), "https://binh.test/later");
}

/// Not seen when pulling from the start means put away, not deleted.
fn losing_sight_of_a_collection_removes_nothing_on_the_server() {
    let mut team = Team::new();
    let other = canonical(json!({ "kind": "collection", "name": "Other" }));
    team.an.disk.create("c-2", None, 1, &other);
    team.an();
    team.binh();
    team.server.grant("binh", COLLECTION, Can::Nothing);
    team.binh();
    assert!(!team.binh.disk.tree().contains_key(FIRST));
    assert!(team.binh.disk.aside().contains("https://a.test/1"));
    assert!(team.on_server(FIRST));
}

/// A long-absent machine forgot an item entirely, while the backup copied over the server still has it.
fn an_item_forgotten_here_comes_back_with_the_old_copy() {
    let mut team = Team::new();
    let copy = team.server.copy();
    team.an.disk.remove(FIRST);
    team.an();
    team.server.forget_deleted(team.server.seq());
    team.binh();
    assert!(!team.binh.disk.tree().contains_key(FIRST));
    team.server.put_back(&copy);
    team.binh();
    assert!(
        team.binh.disk.tree().contains_key(FIRST),
        "did not take back an item the server still has"
    );
}

/// A guest cannot create collections. A request dragged into a collection they made themselves goes
/// back where it was, or nothing edited in it afterwards would reach anyone.
fn a_move_into_a_collection_that_may_not_be_made_is_taken_back() {
    let mut team = Team::new();
    team.server.grant("binh", COLLECTION, Can::Write);
    team.binh();
    let own = canonical(json!({ "kind": "collection", "name": "Own" }));
    team.binh.disk.create("c-9", None, 1, &own);
    team.binh.disk.relocate(FIRST, Some("c-9"), 0);
    team.binh();
    let place = |client: &mut Machine| client.disk.tree()[FIRST].place.parent.clone();
    assert_eq!(place(&mut team.binh).as_deref(), Some(COLLECTION));
    assert!(
        team.binh.disk.tree().contains_key("c-9"),
        "the own collection was lost"
    );
    Team::set_url(&mut team.binh, FIRST, "https://binh.test");
    team.binh();
    team.an();
    assert_eq!(Team::url(&mut team.an, FIRST), "https://binh.test");
}

/// An item larger than a whole pack at the head of the line must not hold back what follows:
/// reporting done means everything sendable has gone up.
#[test]
fn an_item_too_big_to_send_does_not_hold_back_the_rest() {
    let mut team = Team::new();
    let huge = canonical(json!({
        "kind": "request",
        "name": "Too big",
        "description": "x".repeat(9 * 1024 * 1024),
    }));
    team.an.disk.create("a-big", Some(COLLECTION), 2, &huge);
    let small = request("Small", "https://a.test/small");
    team.an.disk.create("z-small", Some(COLLECTION), 3, &small);
    team.an();
    assert!(team.on_server("z-small"));
    assert!(!team.on_server("a-big"));
}

pub fn all() -> [(&'static str, fn()); 13] {
    [
        ("picked again", an_item_picked_again_survives_its_deletion),
        (
            "refused then accepted",
            a_question_refused_once_becomes_shared_when_accepted,
        ),
        (
            "held removal",
            a_held_removal_older_than_the_copy_is_not_asked_again,
        ),
        ("waits for content", a_question_waits_for_its_content),
        (
            "adopted at once",
            files_written_before_a_crash_are_adopted_at_once,
        ),
        (
            "lost sight",
            losing_sight_of_a_collection_removes_nothing_on_the_server,
        ),
        (
            "forgotten then restored",
            an_item_forgotten_here_comes_back_with_the_old_copy,
        ),
        (
            "view dropped on resync",
            the_old_view_is_dropped_before_pulling_again,
        ),
        (
            "view dropped on push",
            a_view_that_changed_under_a_push_is_dropped,
        ),
        (
            "question kept first",
            a_pulled_question_is_kept_before_any_file_is_written,
        ),
        (
            "question waits for pack",
            a_question_waits_for_the_next_pack,
        ),
        (
            "question waits for folder",
            a_question_waits_for_a_folder_that_cannot_go_yet,
        ),
        (
            "moved into what may not be made",
            a_move_into_a_collection_that_may_not_be_made_is_taken_back,
        ),
    ]
}

#[test]
fn each_hand_written_case_holds() {
    for (name, case) in all() {
        println!("{name}");
        case();
    }
}

/// The client's rules, then the two server rules the wrapper can switch off. The server's other
/// rules are watched by the tests of `s1post-server`.
const RULES: [&str; 14] = [
    "hidden-is-deleted",
    "delete-loses-text",
    "adopt-late",
    "mark",
    "mark-changed",
    "own-question",
    "drop-waiting",
    "rewind-without-pull",
    "old-answer",
    "ask-later",
    "split-pack",
    "room-enough",
    "epoch",
    "cleanup-mark",
];

/// Switching off any rule must turn a scenario or a sequence red. A rule nobody watches is a rule
/// someone will tidy away.
#[test]
fn every_rule_has_someone_watching_it() {
    let mut unwatched = vec![];
    for rule in RULES {
        break_rule(Some(rule));
        let cases = all();
        let by_hand = cases
            .iter()
            .find(|(_, case)| std::panic::catch_unwind(case).is_err());
        let found = by_hand.map(|(name, _)| (*name).to_owned()).or_else(|| {
            (1..=600u64).find_map(|seed| {
                let kind = ["none", "back", "rights", "both"][seed as usize % 4];
                let failed = one(seed, &Setup::named(kind), None).is_err();
                failed.then(|| format!("{kind}:{seed}"))
            })
        });
        break_rule(None);
        println!("{rule}: {found:?}");
        if found.is_none() {
            unwatched.push(rule);
        }
    }
    assert_eq!(unwatched, Vec::<&str>::new());
}
