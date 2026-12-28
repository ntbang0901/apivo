//! Push, pull and cleanup, calling the functions directly on a real store.

mod clean;
mod pull;
mod push;
mod rights;

use std::{path::Path, sync::Arc};

use s1post_access::Access;
use s1post_wire::{Answer, Content, Op, Outcome, Page, Place, Pull, Push, Question};
use serde_json::{Value, json};

use super::{pull::Reading, workspaces};
use crate::{
    account::{self, NewAccount, NewCredential, token_hash},
    clock::Clock,
    data::{Store, epoch},
    door::error::Trouble,
};

pub const WS: &str = "w-1";

pub struct World {
    pub dir: tempfile::TempDir,
    pub store: Arc<Store>,
    pub clock: Clock,
}

fn open(dir: &Path, clock: &Clock) -> Arc<Store> {
    Arc::new(Store::open(dir, clock.clone(), Box::new(|_| {})).unwrap())
}

impl World {
    /// One team, one owner `an` and workspace `w-1`.
    pub async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let clock = Clock::default();
        let store = open(dir.path(), &clock);
        store.new_epoch().await.unwrap();
        store
            .writer
            .run(|tx| {
                tx.db
                    .execute("INSERT INTO team (id, name) VALUES ('t1', 'Team')", [])?;
                Ok(())
            })
            .await
            .unwrap();
        let world = Self { dir, store, clock };
        let an = world.person("an", &[]).await;
        world
            .store
            .writer
            .run(move |tx| {
                workspaces::create(tx, "t1", &an.account, None, Some(WS), "Shared").map(drop)
            })
            .await
            .unwrap();
        world
    }

    /// A new person with the roles `(scope, root, role)` on `w-1`. The token is an API key without
    /// limits.
    pub async fn person(&self, name: &str, roles: &[(&str, &str, &str)]) -> Person {
        self.person_limited(name, roles, "{}").await
    }

    pub async fn person_limited(
        &self,
        name: &str,
        roles: &[(&str, &str, &str)],
        limits: &str,
    ) -> Person {
        let name = name.to_owned();
        let limits = limits.to_owned();
        let roles: Vec<(String, String, String)> = roles
            .iter()
            .map(|&(scope, root, role)| (scope.into(), root.into(), role.into()))
            .collect();
        self.store
            .writer
            .run(move |tx| {
                let new = NewAccount {
                    kind: "person",
                    team: Some("t1"),
                    login: Some(&name),
                    name: &name,
                };
                let account = account::create(tx.db, tx.now, &new)?;
                for (scope, root, role) in roles {
                    let place = if scope == "team" { "t1" } else { WS };
                    tx.db.execute(
                        "INSERT INTO role_grant (holder, scope, place, root, role, owner, at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?1, ?6)",
                        rusqlite::params![account, scope, place, root, role, tx.now],
                    )?;
                }
                let key = NewCredential {
                    account: &account,
                    kind: "key",
                    name: "test",
                    client: None,
                    limits: &limits,
                    expires_at: None,
                };
                let token = account::issue(tx.db, tx.now, &key)?.token;
                Ok(Person { account, token })
            })
            .await
            .unwrap()
    }

    pub async fn editor(&self, name: &str) -> Person {
        self.person(name, &[("workspace", "", "editor")]).await
    }

    pub async fn epoch(&self) -> String {
        self.store.readers.read(epoch::current).await.unwrap()
    }

    pub async fn send(&self, who: &Person, push: Push) -> Result<Answer, Trouble> {
        let hash = token_hash(&who.token);
        self.store
            .writer
            .run(move |tx| {
                let access = Access {
                    db: tx.db,
                    now: tx.now,
                };
                let who = access.identify(&hash)?;
                let pass = access.enter(&who, WS)?;
                Ok(super::push::push(tx, &who, &pass, &push)?.answer)
            })
            .await
    }

    /// Pushes a new pack and returns the result for each item.
    pub async fn push(&self, who: &Person, ops: Vec<Op>) -> Vec<Outcome> {
        self.push_with(who, ops, vec![]).await.ops
    }

    pub async fn push_with(&self, who: &Person, ops: Vec<Op>, questions: Vec<Question>) -> Answer {
        let push = Push {
            id: crate::random::hex_id::<16>().unwrap(),
            epoch: self.epoch().await,
            atomic: false,
            ops,
            questions,
        };
        self.send(who, push).await.unwrap()
    }

    pub async fn read<T: Send + 'static>(
        &self,
        who: &Person,
        work: impl FnOnce(&Reading) -> Result<T, Trouble> + Send + 'static,
    ) -> Result<T, Trouble> {
        let hash = token_hash(&who.token);
        let blobs = self.store.blobs.clone();
        let now = self.clock.now();
        self.store
            .readers
            .read(move |db| {
                let access = Access { db, now };
                let who = access.identify(&hash)?;
                let pass = access.enter(&who, WS)?;
                work(&Reading {
                    db,
                    blobs: &blobs,
                    now,
                    who: &who,
                    pass: &pass,
                })
            })
            .await
    }

    pub async fn pull_page(&self, who: &Person, asked: Pull) -> Result<Page, Trouble> {
        self.read(who, move |reading| reading.pull(&asked)).await
    }

    /// Pulls from the start to the end, taking the permission mark like a new client.
    pub async fn everything(&self, who: &Person) -> Page {
        let mut asked = Pull {
            epoch: self.epoch().await,
            view: String::new(),
            after: 0,
            limit: None,
            began: None,
        };
        let mut all = Page {
            items: vec![],
            questions: vec![],
            next: 0,
            more: true,
        };
        while all.more {
            match self.pull_page(who, asked.clone()).await {
                Ok(page) => {
                    asked.after = page.next;
                    all.next = page.next;
                    all.more = page.more;
                    all.items.extend(page.items);
                    all.questions.extend(page.questions);
                }
                Err(Trouble::Api(error)) if error.detail.is_some() => {
                    let detail = error.detail.unwrap();
                    asked.view = detail["view"].as_str().unwrap().into();
                    asked.began = detail["seq"].as_i64();
                    asked.after = 0;
                }
                Err(other) => panic!("{other}"),
            }
        }
        all
    }

    /// Copies the current store to a file.
    pub fn copy_to(&self, target: &Path) {
        let db = rusqlite::Connection::open(self.dir.path().join("server.db")).unwrap();
        db.execute("VACUUM INTO ?1", [target.to_str().unwrap()])
            .unwrap();
    }

    /// Shuts down and reopens, optionally with an old store file copied over it.
    pub async fn restart(self, old: Option<&Path>) -> Self {
        let Self { dir, store, clock } = self;
        drop(Arc::into_inner(store).expect("something still holds the store"));
        if let Some(old) = old {
            for tail in ["-wal", "-shm"] {
                let _ = std::fs::remove_file(dir.path().join(format!("server.db{tail}")));
            }
            std::fs::copy(old, dir.path().join("server.db")).unwrap();
        }
        let store = open(dir.path(), &clock);
        store.new_epoch().await.unwrap();
        Self { dir, store, clock }
    }
}

#[derive(Clone)]
pub struct Person {
    pub account: String,
    pub token: String,
}

pub fn content(kind: &str, name: &str) -> Content {
    match json!({ "kind": kind, "name": name }) {
        Value::Object(map) => map,
        _ => unreachable!(),
    }
}

pub fn new_item(id: &str, kind: &str, parent: Option<&str>) -> Op {
    Op {
        id: id.into(),
        kind: kind.into(),
        base_content: None,
        base_place: None,
        content: Some(content(kind, id)),
        place: Some(Place {
            parent: parent.map(Into::into),
            order: 1,
        }),
        delete: false,
    }
}

pub fn edit(id: &str, kind: &str, base: i64, name: &str) -> Op {
    Op {
        base_content: Some(base),
        place: None,
        content: Some(content(kind, name)),
        ..new_item(id, kind, None)
    }
}

pub fn move_to(id: &str, kind: &str, base: i64, parent: Option<&str>) -> Op {
    Op {
        content: None,
        base_place: Some(base),
        ..new_item(id, kind, parent)
    }
}

pub fn delete(id: &str, kind: &str, bases: (i64, i64)) -> Op {
    Op {
        base_content: Some(bases.0),
        base_place: Some(bases.1),
        content: None,
        place: None,
        delete: true,
        ..new_item(id, kind, None)
    }
}

pub fn revs(outcome: &Outcome) -> (i64, i64) {
    match outcome {
        Outcome::Done {
            content_rev,
            place_rev,
        } => (*content_rev, *place_rev),
        other => panic!("could not enter: {other:?}"),
    }
}
