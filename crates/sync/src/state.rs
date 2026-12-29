//! What this machine remembers between runs, and how to talk to the disk.

use std::collections::{BTreeMap, BTreeSet};

use apivo_store::Content;
use apivo_wire::{Epoch, Place, Push, Question, Remote};
use serde::{Deserialize, Serialize};

/// Two items with fixed IDs on every machine: the globals, and the workspace name and description.
pub const GLOBALS: &str = apivo_store::GLOBALS;
pub const MANIFEST: &str = "manifest";
/// Kind of the item holding the workspace name and description.
pub(crate) const WORKSPACE: &str = "workspace";

/// An item as it is on disk.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub kind: String,
    pub place: Place,
    pub content: Content,
    /// An unreadable file: we know it is still there and where it is, not what is inside.
    pub broken: bool,
}

pub type Snapshot = BTreeMap<String, Node>;

/// What the server and this machine both knew at the last sync.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Base {
    pub kind: String,
    pub place: Place,
    pub content: Content,
    pub content_rev: i64,
    pub place_rev: i64,
    pub deleted: bool,
}

impl From<&Remote> for Base {
    fn from(remote: &Remote) -> Self {
        Self {
            kind: remote.kind.clone(),
            place: remote.place.clone(),
            content: remote.content.clone(),
            content_rev: remote.content_rev,
            place_rev: remote.place_rev,
            deleted: remote.deleted,
        }
    }
}

/// Why a change from the server could not be written to file yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Reason {
    /// The file on this machine is broken.
    Broken,
    /// An item kind this app version does not know.
    Newer,
    /// There is nowhere in the workspace to put it.
    NotTaken,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Held {
    pub reason: Reason,
    pub remote: Remote,
}

/// A file being written, with the base it takes once writing is done.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Applying {
    /// The local copy right before writing.
    pub before: Option<(Content, Place)>,
    pub result: Option<(Content, Place)>,
    /// `None` means the item can no longer be seen, so there is no base any more.
    pub base: Option<Base>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Refusal {
    /// View access only.
    Denied,
    /// The server can never accept this version.
    Invalid,
}

/// Refused content: kept on this machine and not sent again until it is edited further.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Refused {
    pub content: Content,
    pub parent: Option<String>,
    pub why: Refusal,
}

/// A question this machine holds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Asking {
    pub question: Question,
    /// Not sent to the server yet.
    pub unsent: bool,
    /// The server did not take it because this person may not edit that item. Exists only on this
    /// machine.
    pub own: bool,
    /// The person on the other side of the clash. Empty when unknown.
    pub by: String,
    /// `by` wrote `question.theirs`: this machine did the merge, so `question.mine` is the user's
    /// text here. Otherwise `by` did the merge and wrote `question.mine`.
    #[serde(default)]
    pub by_theirs: bool,
    /// This machine held `question.theirs` before hearing of the question sent by the other
    /// machine.
    #[serde(default)]
    pub had: bool,
    /// When this machine heard of the question, in milliseconds.
    pub at: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub cursor: i64,
    /// Highest number ever heard from the server, in a push or pull answer.
    pub seen: i64,
    /// Permission mark. Empty means pulling from the start is required.
    pub view: String,
    pub chain: Vec<Epoch>,
    pub base: BTreeMap<String, Base>,
    /// Changes received but not yet written to file.
    pub held: BTreeMap<String, Held>,
    pub applying: BTreeMap<String, Applying>,
    /// The pack waiting for an answer. Resending exactly this pack makes the server act only once.
    pub outbox: Option<Push>,
    pub questions: BTreeMap<String, Asking>,
    pub refused: BTreeMap<String, Refused>,
    /// A move or delete that was refused: put back as on the server.
    pub undo: BTreeSet<String>,
    /// The ID already exists somewhere unseen: put the local copy in the trash.
    pub taken: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Head {
    pub cursor: i64,
    pub seen: i64,
    pub view: String,
    pub chain: Vec<Epoch>,
}

/// Only the rows changed since the last write. `None` removes the row.
#[derive(Debug, Default)]
pub struct Delta {
    pub head: Option<Head>,
    pub base: Vec<(String, Option<Base>)>,
    pub held: Vec<(String, Option<Held>)>,
    pub applying: Vec<(String, Option<Applying>)>,
    pub outbox: Option<Option<Push>>,
    pub questions: Vec<(String, Option<Asking>)>,
    pub refused: Vec<(String, Option<Refused>)>,
    pub undo: Option<BTreeSet<String>>,
    pub taken: Option<BTreeSet<String>>,
}

fn rows<T: Clone + PartialEq>(
    old: &BTreeMap<String, T>,
    new: &BTreeMap<String, T>,
) -> Vec<(String, Option<T>)> {
    let gone = old.keys().filter(|key| !new.contains_key(*key));
    let changed = new
        .iter()
        .filter(|(key, value)| old.get(*key) != Some(value));
    gone.map(|key| (key.clone(), None))
        .chain(changed.map(|(key, value)| (key.clone(), Some(value.clone()))))
        .collect()
}

fn put_rows<T: Clone>(into: &mut BTreeMap<String, T>, rows: &[(String, Option<T>)]) {
    for (key, value) in rows {
        match value {
            Some(value) => drop(into.insert(key.clone(), value.clone())),
            None => drop(into.remove(key)),
        }
    }
}

impl State {
    fn head(&self) -> Head {
        Head {
            cursor: self.cursor,
            seen: self.seen,
            view: self.view.clone(),
            chain: self.chain.clone(),
        }
    }
}

impl Delta {
    pub fn between(old: &State, new: &State) -> Self {
        let head = new.head();
        Self {
            head: (old.head() != head).then_some(head),
            base: rows(&old.base, &new.base),
            held: rows(&old.held, &new.held),
            applying: rows(&old.applying, &new.applying),
            outbox: (old.outbox != new.outbox).then(|| new.outbox.clone()),
            questions: rows(&old.questions, &new.questions),
            refused: rows(&old.refused, &new.refused),
            undo: (old.undo != new.undo).then(|| new.undo.clone()),
            taken: (old.taken != new.taken).then(|| new.taken.clone()),
        }
    }

    pub fn apply_to(&self, state: &mut State) {
        if let Some(head) = &self.head {
            state.cursor = head.cursor;
            state.seen = head.seen;
            state.view.clone_from(&head.view);
            state.chain.clone_from(&head.chain);
        }
        put_rows(&mut state.base, &self.base);
        put_rows(&mut state.held, &self.held);
        put_rows(&mut state.applying, &self.applying);
        if let Some(outbox) = &self.outbox {
            state.outbox.clone_from(outbox);
        }
        put_rows(&mut state.questions, &self.questions);
        put_rows(&mut state.refused, &self.refused);
        if let Some(undo) = &self.undo {
            state.undo.clone_from(undo);
        }
        if let Some(taken) = &self.taken {
            state.taken.clone_from(taken);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.head.is_none()
            && self.base.is_empty()
            && self.held.is_empty()
            && self.applying.is_empty()
            && self.outbox.is_none()
            && self.questions.is_empty()
            && self.refused.is_empty()
            && self.undo.is_none()
            && self.taken.is_none()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Trouble {
    /// A file changed while syncing, for example by an editor. Drop this run and take a new
    /// snapshot.
    #[error("a file changed while syncing")]
    Changed,
    #[error("{0}")]
    Failed(String),
}

/// The working folder on one machine and its memory.
pub trait Disk {
    fn snapshot(&mut self) -> Result<Snapshot, Trouble>;
    fn put(&mut self, id: &str, node: &Node) -> Result<(), Trouble>;
    /// Removes it from the workspace to somewhere it can be recovered from. `aside` means because
    /// it may no longer be seen, not because anyone deleted it. `by` is who deleted it, when known.
    fn trash(&mut self, id: &str, aside: bool, by: &str) -> Result<(), Trouble>;
    /// Something on this machine is in the way of this item, such as a symlink of the user's own:
    /// `put` would fail every time.
    fn is_blocked(&self, _id: &str, _: &Content) -> bool {
        false
    }
    /// The item, whose last shared content is given, or a file it carries sits behind a symlink of
    /// the user's own: it looks missing, but nobody removed it.
    fn is_behind_link(&self, _id: &str, _: &Content) -> bool {
        false
    }
    /// The user still has to look at this item before anyone else gets it. `shared` is what the
    /// server has of it.
    fn waits(&self, _: &Node, _shared: Option<&Content>) -> bool {
        false
    }
    /// Every file just written is on disk.
    fn settle(&mut self) -> Result<(), Trouble>;
    fn load(&mut self) -> Result<State, Trouble>;
    /// One write is one transaction.
    fn commit(&mut self, change: &Delta) -> Result<(), Trouble>;
    /// There is a broken file whose item is unknown, so do not conclude that any item was deleted.
    fn unsure(&self) -> bool {
        false
    }
    /// Of the items no longer on this machine, those the app itself deleted.
    fn explained(&mut self, ids: &[String]) -> Result<BTreeSet<String>, Trouble> {
        Ok(ids.iter().cloned().collect())
    }
}
