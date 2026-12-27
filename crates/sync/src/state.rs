//! Những gì máy này nhớ giữa các lượt, và cách nói chuyện với đĩa.

use std::collections::{BTreeMap, BTreeSet};

use s1post_store::Content;
use s1post_wire::{Epoch, Place, Push, Question, Remote};
use serde::{Deserialize, Serialize};

/// Hai phần tử có ID cố định trên mọi máy: biến toàn cục, và tên cùng mô tả của workspace.
pub const GLOBALS: &str = s1post_store::GLOBALS;
pub const MANIFEST: &str = "manifest";

/// Một phần tử như đang nằm trên đĩa.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub kind: String,
    pub place: Place,
    pub content: Content,
    /// File không đọc được: biết nó còn đó, biết nó nằm ở đâu, không biết bên trong có gì.
    pub broken: bool,
}

pub type Snapshot = BTreeMap<String, Node>;

/// Điều server và máy này cùng biết ở lần đồng bộ gần nhất.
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

/// Vì sao một thay đổi từ server chưa ghi được xuống file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Reason {
    /// File ở máy đang hỏng.
    Broken,
    /// Loại phần tử bản app này chưa biết.
    Newer,
    /// Không có chỗ đặt nó trong workspace.
    NotTaken,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Held {
    pub reason: Reason,
    pub remote: Remote,
}

/// Một file đang ghi dở, kèm bản nền sẽ nhận khi ghi xong.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Applying {
    /// Bản ở máy ngay trước khi ghi.
    pub before: Option<(Content, Place)>,
    pub result: Option<(Content, Place)>,
    /// `None` là phần tử không còn thấy được, nên không còn bản nền.
    pub base: Option<Base>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Refusal {
    /// Chỉ có quyền xem.
    Denied,
    /// Server không bao giờ nhận được bản này.
    Invalid,
}

/// Nội dung đã bị từ chối: giữ ở máy, chưa sửa thêm thì thôi gửi.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Refused {
    pub content: Content,
    pub parent: Option<String>,
    pub why: Refusal,
}

/// Một câu hỏi máy này đang giữ.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Asking {
    pub question: Question,
    /// Chưa gửi lên server.
    pub unsent: bool,
    /// Server không nhận vì người này không được sửa phần tử đó. Chỉ có ở máy này.
    pub own: bool,
    /// Người ở phía bên kia chỗ đụng. Trống khi không biết.
    pub by: String,
    /// `by` viết `question.theirs`: máy này là bên ghép, nên `question.mine` là chữ người dùng ở đây.
    /// Không thì `by` là người ghép và viết `question.mine`.
    #[serde(default)]
    pub by_theirs: bool,
    /// Máy này từng giữ `question.theirs` trước khi nghe tới câu hỏi do máy khác gửi.
    #[serde(default)]
    pub had: bool,
    /// Lúc máy này nghe tới câu hỏi, mili giây.
    pub at: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub cursor: i64,
    /// Số lớn nhất từng nghe từ server, trong câu trả lời đẩy hay kéo.
    pub seen: i64,
    /// Dấu quyền. Trống là phải kéo lại từ đầu.
    pub view: String,
    pub chain: Vec<Epoch>,
    pub base: BTreeMap<String, Base>,
    /// Thay đổi đã nhận nhưng chưa ghi được xuống file.
    pub held: BTreeMap<String, Held>,
    pub applying: BTreeMap<String, Applying>,
    /// Gói đang chờ câu trả lời. Gửi lại đúng gói này thì server không làm hai lần.
    pub outbox: Option<Push>,
    pub questions: BTreeMap<String, Asking>,
    pub refused: BTreeMap<String, Refused>,
    /// Việc chuyển hoặc xóa đã bị từ chối: đưa về như server.
    pub undo: BTreeSet<String>,
    /// ID đã có ở chỗ không thấy được: cất bản ở máy sang thùng rác.
    pub taken: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Head {
    pub cursor: i64,
    pub seen: i64,
    pub view: String,
    pub chain: Vec<Epoch>,
}

/// Chỉ những dòng đã đổi so với lần ghi trước. `None` là bỏ dòng đó.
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
    /// File đổi ngay trong lúc đồng bộ, ví dụ do trình soạn thảo. Bỏ lượt này và chụp lại.
    #[error("file vừa bị sửa trong lúc đồng bộ")]
    Changed,
    #[error("{0}")]
    Failed(String),
}

/// Thư mục làm việc trên một máy và chỗ nhớ đi kèm.
pub trait Disk {
    fn snapshot(&mut self) -> Result<Snapshot, Trouble>;
    fn put(&mut self, id: &str, node: &Node) -> Result<(), Trouble>;
    /// Bỏ khỏi workspace vào chỗ lấy lại được. `aside` là vì không còn quyền xem, không phải vì ai
    /// đã xóa. `by` là người đã xóa, khi biết.
    fn trash(&mut self, id: &str, aside: bool, by: &str) -> Result<(), Trouble>;
    /// Mọi file vừa ghi đã nằm trên đĩa.
    fn settle(&mut self) -> Result<(), Trouble>;
    fn load(&mut self) -> Result<State, Trouble>;
    /// Ghi một lượt là một giao dịch.
    fn commit(&mut self, change: &Delta) -> Result<(), Trouble>;
    /// Có file hỏng mà không biết là phần tử nào, nên đừng kết luận phần tử nào đã bị xóa.
    fn unsure(&self) -> bool {
        false
    }
    /// Trong những phần tử không còn ở máy, cái nào chính app đã xóa.
    fn explained(&mut self, ids: &[String]) -> Result<BTreeSet<String>, Trouble> {
        Ok(ids.iter().cloned().collect())
    }
}
