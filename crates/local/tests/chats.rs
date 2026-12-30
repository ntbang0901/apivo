use apivo_local::{Chat, ChatLine, Db, now};

fn chat(workspace: &str, id: &str) -> Chat {
    Chat {
        id: id.into(),
        workspace: workspace.into(),
        agent: "codex".into(),
        title: "Vì sao 422? 🤔".into(),
        session: "s".into(),
        resumable: true,
        folder: String::new(),
        updated_at: now(),
    }
}

fn line(seq: i64, rev: i64, body: &str) -> ChatLine {
    ChatLine {
        seq,
        rev,
        body: body.into(),
    }
}

#[test]
fn a_chat_is_listed_once_something_is_said_and_stays_in_its_workspace() {
    let db = Db::in_memory().unwrap();
    db.add_chat(&chat("w", "1")).unwrap();
    assert_eq!(db.chats("w").unwrap(), []);
    db.put_chat_line("1", &line(1, 1, "{}")).unwrap();
    db.put_chat_line("1", &line(2, 2, "a")).unwrap();
    db.put_chat_line("1", &line(1, 3, "b")).unwrap();
    assert_eq!(db.chats("w").unwrap().len(), 1);
    assert_eq!(db.chat("v", "1").unwrap(), None);
    assert_eq!(db.chat_end("1").unwrap(), (2, 3));
    assert_eq!(db.chat_lines("1", 2).unwrap(), [line(1, 3, "b")]);
    assert!(!db.rename_chat("v", "1", "khác").unwrap());

    assert!(db.set_chat_removed("w", "1", true).unwrap());
    assert_eq!(db.chats("w").unwrap(), []);
    db.set_chat_removed("w", "1", false).unwrap();
    assert_eq!(db.chats("w").unwrap().len(), 1);
}

#[test]
fn old_removed_and_empty_chats_are_dropped_with_their_lines() {
    let db = Db::in_memory().unwrap();
    for id in ["old", "removed", "empty", "kept"] {
        let updated_at = if id == "old" { 5 } else { now() };
        let one = Chat {
            updated_at,
            ..chat("w", id)
        };
        db.add_chat(&one).unwrap();
        if id != "empty" {
            db.put_chat_line(id, &line(1, 1, "{}")).unwrap();
        }
    }
    db.set_chat_removed("w", "removed", true).unwrap();
    db.purge_chats(10, now() + 1).unwrap();
    let left: Vec<String> = db
        .chats("w")
        .unwrap()
        .into_iter()
        .map(|one| one.id)
        .collect();
    assert_eq!(left, ["kept"]);
    assert_eq!(db.chat_lines("old", 0).unwrap(), []);
}

#[test]
fn each_part_of_a_chat_changes_without_writing_the_others_back() {
    let db = Db::in_memory().unwrap();
    let mut one = chat("w", "1");
    one.title = String::new();
    one.updated_at = 5;
    db.add_chat(&one).unwrap();
    db.touch_chat("1", "First words").unwrap();
    db.rename_chat("w", "1", "Orders").unwrap();
    db.touch_chat("1", "Later words").unwrap();
    db.set_chat_session("1", "s2", false).unwrap();
    db.set_chat_folder("1", "/code").unwrap();
    let kept = db.chat("w", "1").unwrap().unwrap();
    assert_eq!((&*kept.title, &*kept.session), ("Orders", "s2"));
    assert_eq!((kept.resumable, &*kept.folder), (false, "/code"));
    assert!(kept.updated_at > 5);
}
