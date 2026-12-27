//! Server giả: một SQLite trong bộ nhớ, một số thứ tự chung, quyền ở mức phần tử ngoài cùng. Cùng
//! luật nhận gói với server thật, vì cả hai gọi `s1post_wire::judge`.

use rusqlite::{Connection, OptionalExtension, params};
use s1post_wire::{
    Answer, Asked, At, Content, Epoch, News, Op, Outcome, Page, Place, Pull, Push, Question,
    Remote, Rights, Row, Tree, Verdict, Want, judge,
};

/// Mỗi lần khởi động thì số thứ tự nhảy một đoạn dài. Kho bị chép lùi thì số cũ và số mới không
/// trùng nhau.
const JUMP: i64 = 1 << 32;

/// Cố ý bỏ một luật của server, để biết bài thử có bắt được không.
pub fn broken(rule: &str) -> bool {
    crate::BROKEN_SERVER.get() == Some(rule)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Can {
    Nothing,
    See,
    Write,
}

const SCHEMA: &str = "
CREATE TABLE meta(one INTEGER PRIMARY KEY CHECK(one=1), seq INTEGER NOT NULL, floor INTEGER NOT NULL) STRICT;
CREATE TABLE epoch(number INTEGER PRIMARY KEY, id TEXT NOT NULL, seq INTEGER NOT NULL) STRICT;
CREATE TABLE grants(account TEXT NOT NULL, root TEXT NOT NULL, can INTEGER NOT NULL, PRIMARY KEY(account, root)) STRICT, WITHOUT ROWID;
CREATE TABLE item(
  id TEXT PRIMARY KEY, kind TEXT NOT NULL, root TEXT NOT NULL, parent TEXT, position INTEGER NOT NULL,
  content TEXT NOT NULL, content_rev INTEGER NOT NULL, place_rev INTEGER NOT NULL, seq INTEGER NOT NULL,
  deleted INTEGER NOT NULL, changed_by TEXT NOT NULL) STRICT, WITHOUT ROWID;
CREATE UNIQUE INDEX item_seq ON item(seq);
CREATE INDEX item_parent ON item(parent) WHERE deleted = 0;
CREATE TABLE item_version(
  seq INTEGER PRIMARY KEY, item TEXT NOT NULL, kind TEXT NOT NULL, root TEXT NOT NULL, parent TEXT,
  position INTEGER NOT NULL, content TEXT NOT NULL, content_rev INTEGER NOT NULL, place_rev INTEGER NOT NULL,
  deleted INTEGER NOT NULL, changed_by TEXT NOT NULL) STRICT;
CREATE INDEX item_version_item ON item_version(item, seq);
CREATE TABLE item_left(item TEXT NOT NULL, root TEXT NOT NULL, seq INTEGER NOT NULL, PRIMARY KEY(item, root)) STRICT, WITHOUT ROWID;
CREATE INDEX item_left_seq ON item_left(seq);
CREATE TABLE push(account TEXT NOT NULL, id TEXT NOT NULL, answer TEXT NOT NULL, PRIMARY KEY(account, id)) STRICT, WITHOUT ROWID;
CREATE TABLE question(
  id TEXT PRIMARY KEY, item TEXT NOT NULL, fields TEXT NOT NULL, mine TEXT NOT NULL, theirs TEXT NOT NULL,
  seq INTEGER NOT NULL, settled INTEGER NOT NULL) STRICT, WITHOUT ROWID;
";

pub enum Reply<T> {
    Forked,
    Resync { view: String, seq: i64 },
    Fine(T),
}

pub struct Server {
    pub db: Connection,
    pub atomic: bool,
    pub pushes: usize,
    pub stale: usize,
    pub refused: usize,
    pub unseen: usize,
    pub resyncs: usize,
    pub log: Vec<(String, Push, Answer)>,
}

struct Grants<'a> {
    server: &'a Server,
    account: &'a str,
}

impl Rights for Grants<'_> {
    fn may(&self, root: &str, want: Want) -> bool {
        match self.server.can(self.account, root) {
            Can::Nothing => false,
            Can::See => want == Want::See,
            Can::Write => true,
        }
    }
}

struct Rows<'a>(&'a Connection);

impl Tree for Rows<'_> {
    fn row(&self, id: &str) -> Option<Row> {
        row(self.0, id)
    }
    fn has_children(&self, id: &str) -> bool {
        let query = "SELECT 1 FROM item WHERE parent=?1 AND deleted=0";
        self.0.prepare_cached(query).unwrap().exists([id]).unwrap()
    }
}

fn row(db: &Connection, id: &str) -> Option<Row> {
    let query =
        "SELECT kind,root,parent,position,content_rev,place_rev,deleted FROM item WHERE id=?1";
    db.prepare_cached(query)
        .unwrap()
        .query_row([id], |r| {
            Ok(Row {
                kind: r.get(0)?,
                root: r.get(1)?,
                place: Place {
                    parent: r.get(2)?,
                    order: r.get(3)?,
                },
                content_rev: r.get(4)?,
                place_rev: r.get(5)?,
                deleted: r.get(6)?,
            })
        })
        .optional()
        .unwrap()
}

fn text(content: &Content) -> String {
    serde_json::to_string(content).unwrap()
}

fn parse(text: &str) -> Content {
    serde_json::from_str(text).unwrap()
}

const REMOTE: &str =
    "id,kind,root,parent,position,content,content_rev,place_rev,deleted,seq,changed_by";

fn remote(r: &rusqlite::Row) -> rusqlite::Result<Remote> {
    Ok(Remote {
        id: r.get(0)?,
        kind: r.get(1)?,
        root: r.get(2)?,
        place: Place {
            parent: r.get(3)?,
            order: r.get(4)?,
        },
        content: parse(&r.get::<_, String>(5)?),
        content_rev: r.get(6)?,
        place_rev: r.get(7)?,
        deleted: r.get(8)?,
        seq: r.get(9)?,
        by: r.get(10)?,
    })
}

fn question(r: &rusqlite::Row) -> rusqlite::Result<Question> {
    let fields: String = r.get(2)?;
    Ok(Question {
        id: r.get(0)?,
        item: r.get(1)?,
        fields: serde_json::from_str(&fields).unwrap(),
        mine: parse(&r.get::<_, String>(3)?),
        theirs: parse(&r.get::<_, String>(4)?),
        seq: r.get(5)?,
        settled: r.get(6)?,
        on: 0,
    })
}

impl Server {
    pub fn new() -> Self {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(SCHEMA).unwrap();
        db.execute("INSERT INTO meta VALUES(1,0,0)", []).unwrap();
        let mut made = Self {
            db,
            atomic: false,
            pushes: 0,
            stale: 0,
            refused: 0,
            unseen: 0,
            resyncs: 0,
            log: vec![],
        };
        made.start();
        made
    }

    /// Mỗi lần khởi động là một đời mới. Server không cần biết mình vừa bị chép lùi hay chỉ tắt mở
    /// lại.
    pub fn start(&mut self) {
        let id = uuid::Uuid::new_v4().simple().to_string()[..16].to_owned();
        let insert =
            "INSERT INTO epoch SELECT ifnull(max(number)+1,0),?1,(SELECT seq FROM meta) FROM epoch";
        self.db.execute(insert, [id]).unwrap();
        self.db
            .execute("UPDATE meta SET seq=seq+?1", [JUMP])
            .unwrap();
    }

    pub fn copy(&mut self) -> Vec<u8> {
        self.db.serialize("main").unwrap().to_vec()
    }

    /// Có người chép file kho cũ đè lên rồi mở lại.
    pub fn put_back(&mut self, bytes: &[u8]) {
        let mut db = Connection::open_in_memory().unwrap();
        db.deserialize_read_exact("main", bytes, bytes.len(), false)
            .unwrap();
        self.db = db;
        if !broken("doi") {
            self.start();
        }
    }

    pub fn seq(&self) -> i64 {
        let query = "SELECT seq FROM meta";
        self.db
            .prepare_cached(query)
            .unwrap()
            .query_row([], |r| r.get(0))
            .unwrap()
    }

    fn next_seq(&self) -> i64 {
        let query = "UPDATE meta SET seq=seq+1 RETURNING seq";
        self.db
            .prepare_cached(query)
            .unwrap()
            .query_row([], |r| r.get(0))
            .unwrap()
    }

    pub fn chain(&self) -> Vec<Epoch> {
        let mut query = self
            .db
            .prepare_cached("SELECT id, seq FROM epoch ORDER BY number")
            .unwrap();
        let rows = query.query_map([], |r| {
            Ok(Epoch {
                id: r.get(0)?,
                seq: r.get(1)?,
            })
        });
        rows.unwrap().map(Result::unwrap).collect()
    }

    fn epoch(&self) -> String {
        self.chain().last().unwrap().id.clone()
    }

    pub fn grant(&self, account: &str, root: &str, can: Can) {
        let insert = "INSERT OR REPLACE INTO grants VALUES(?1,?2,?3)";
        self.db
            .execute(insert, params![account, root, can as i64])
            .unwrap();
    }

    pub fn can(&self, account: &str, root: &str) -> Can {
        let query = "SELECT can FROM grants WHERE account=?1 AND root=?2";
        let can: Option<i64> = (self.db.prepare_cached(query).unwrap())
            .query_row([account, root], |r| r.get(0))
            .optional()
            .unwrap();
        match can {
            Some(0) => Can::Nothing,
            Some(1) => Can::See,
            _ => Can::Write,
        }
    }

    /// Những dòng quyết định người này thấy gì, không phải danh sách nhìn thấy. Không bao giờ
    /// trống, vì máy khách dùng chữ trống để đòi kéo lại từ đầu.
    fn view(&self, account: &str) -> String {
        let query = "SELECT root,can FROM grants WHERE account=?1 ORDER BY root";
        let mut query = self.db.prepare_cached(query).unwrap();
        let rows = query.query_map([account], |r| {
            Ok(format!(
                "{} {};",
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?
            ))
        });
        format!(
            "v:{}",
            rows.unwrap().map(Result::unwrap).collect::<String>()
        )
    }

    pub fn push(&mut self, account: &str, push: &Push) -> Reply<Answer> {
        if push.epoch != self.epoch() {
            return Reply::Forked;
        }
        self.db.execute_batch("BEGIN IMMEDIATE").unwrap();
        let query = "SELECT answer FROM push WHERE account=?1 AND id=?2";
        let old: Option<String> = (self.db.query_row(query, [account, &push.id], |r| r.get(0)))
            .optional()
            .unwrap();
        if let Some(old) = old {
            self.db.execute_batch("COMMIT").unwrap();
            return Reply::Fine(serde_json::from_str(&old).unwrap());
        }
        if self.atomic {
            self.db.execute_batch("SAVEPOINT pack").unwrap();
        }
        let mut done: Vec<Outcome> = push.ops.iter().map(|op| self.one(account, op)).collect();
        if self.atomic {
            let is_done = |outcome: &Outcome| matches!(outcome, Outcome::Done { .. });
            if !done.iter().all(is_done) {
                self.db.execute_batch("ROLLBACK TO pack").unwrap();
                for outcome in done.iter_mut().filter(|outcome| is_done(outcome)) {
                    *outcome = Outcome::Skipped;
                }
            }
            self.db.execute_batch("RELEASE pack").unwrap();
        }
        let sent = |item: &str| {
            let mut pairs = push.ops.iter().zip(&done);
            let found = pairs.find(|(op, _)| op.id == item && op.content.is_some());
            found.map(|(_, outcome)| matches!(outcome, Outcome::Done { .. }))
        };
        let asked: Vec<Asked> = (push.questions.iter())
            .map(|q| {
                let sent = if broken("cau-hoi-truoc") {
                    None
                } else {
                    sent(&q.item)
                };
                self.ask(account, q, sent)
            })
            .collect();
        let answer = Answer {
            seq: self.seq(),
            view: self.view(account),
            ops: done,
            questions: asked,
        };
        let insert = "INSERT INTO push VALUES(?1,?2,?3)";
        let kept = serde_json::to_string(&answer).unwrap();
        self.db
            .execute(insert, params![account, push.id, kept])
            .unwrap();
        self.db.execute_batch("COMMIT").unwrap();
        self.pushes += 1;
        self.log
            .push((account.into(), push.clone(), answer.clone()));
        for outcome in &answer.ops {
            match outcome {
                Outcome::Done { .. } => {}
                Outcome::Stale => self.stale += 1,
                _ => self.refused += 1,
            }
        }
        Reply::Fine(answer)
    }

    /// `sent` là nội dung của phần tử có đi cùng gói không, và có vào được không.
    fn ask(&self, account: &str, q: &Question, sent: Option<bool>) -> Asked {
        // Ai không sửa được phần tử thì cũng không được ghi chữ vào câu hỏi của nó.
        if row(&self.db, &q.item).is_none_or(|row| self.can(account, &row.root) != Can::Write) {
            return Asked::Refused;
        }
        if sent == Some(false) {
            // Câu hỏi nói về bản đã ghép. Bản đó chưa lên mà người khác trả lời trước thì lúc nó lên,
            // câu trả lời bị đè mà không ai biết.
            return Asked::Later;
        }
        // Trả lời trên nội dung cũ thì chưa tính.
        let now = row(&self.db, &q.item).unwrap();
        let settled = q.settled
            && (sent.is_some() || now.deleted || now.content_rev == q.on || broken("tra-loi-cu"));
        let query = "SELECT settled FROM question WHERE id=?1";
        let known: Option<bool> = (self.db.prepare_cached(query).unwrap())
            .query_row([&q.id], |r| r.get(0))
            .optional()
            .unwrap();
        if known.is_some_and(|known| known != settled) {
            let update = "UPDATE question SET settled=?2, seq=?3 WHERE id=?1";
            self.db
                .execute(update, params![q.id, settled, self.next_seq()])
                .unwrap();
        }
        if known.is_none() && !settled {
            let fields = serde_json::to_string(&q.fields).unwrap();
            let insert = "INSERT INTO question VALUES(?1,?2,?3,?4,?5,?6,0)";
            let values = params![
                q.id,
                q.item,
                fields,
                text(&q.mine),
                text(&q.theirs),
                self.next_seq()
            ];
            self.db.execute(insert, values).unwrap();
        }
        if settled == q.settled {
            Asked::Done
        } else {
            Asked::Open
        }
    }

    fn one(&self, account: &str, op: &Op) -> Outcome {
        let rights = Grants {
            server: self,
            account,
        };
        let root = match judge(&Rows(&self.db), &rights, op) {
            Ok(Verdict::Write { root }) => root,
            Ok(Verdict::Already(outcome)) | Err(outcome) => return outcome,
        };
        let now = row(&self.db, &op.id);
        let seq = self.next_seq();
        let content = match &op.content {
            Some(content) => text(content),
            None => (self.db)
                .query_row("SELECT content FROM item WHERE id=?1", [&op.id], |r| {
                    r.get(0)
                })
                .unwrap(),
        };
        let place = op
            .place
            .clone()
            .unwrap_or_else(|| now.as_ref().unwrap().place.clone());
        let content_rev = if op.content.is_some() || op.delete {
            seq
        } else {
            now.as_ref().unwrap().content_rev
        };
        let place_rev = if op.place.is_some() || op.delete {
            seq
        } else {
            now.as_ref().unwrap().place_rev
        };
        // Cả khi sống lại ở chỗ khác: người thấy chỗ mới chưa có câu hỏi cũ của nó.
        let (old_root, old_kind) = now.map(|now| (now.root, now.kind)).unzip();
        // Loại đi cùng nội dung: gói chỉ đổi chỗ không được kéo loại cũ của máy gửi về.
        let kind = if op.content.is_some() || broken("loai") {
            op.kind.clone()
        } else {
            old_kind.unwrap_or_else(|| op.kind.clone())
        };
        let new = Row {
            kind,
            root: root.clone(),
            place,
            content_rev,
            place_rev,
            deleted: op.delete,
        };
        self.put(account, &op.id, &new, &content, seq);
        if let Some(old) = old_root.filter(|old| *old != root) {
            self.left(&op.id, &old, seq);
            if !broken("nhanh") {
                self.move_inside(account, &op.id, &old, &root);
            }
        }
        Outcome::Done {
            content_rev,
            place_rev,
        }
    }

    /// Cả nhánh đổi phần tử ngoài cùng theo folder vừa chuyển.
    fn move_inside(&self, account: &str, id: &str, old: &str, root: &str) {
        let query = "SELECT id FROM item WHERE parent=?1 AND deleted=0";
        let mut query = self.db.prepare_cached(query).unwrap();
        let inside: Vec<String> = (query.query_map([id], |r| r.get(0)).unwrap())
            .map(Result::unwrap)
            .collect();
        for child in inside {
            let seq = self.next_seq();
            let new = Row {
                root: root.into(),
                ..row(&self.db, &child).unwrap()
            };
            let content: String = (self.db)
                .query_row("SELECT content FROM item WHERE id=?1", [&child], |r| {
                    r.get(0)
                })
                .unwrap();
            self.put(account, &child, &new, &content, seq);
            self.left(&child, old, seq);
            self.move_inside(account, &child, old, root);
        }
    }

    fn left(&self, id: &str, root: &str, seq: i64) {
        let insert = "INSERT OR REPLACE INTO item_left VALUES(?1,?2,?3)";
        self.db.execute(insert, params![id, root, seq]).unwrap();
        // Câu hỏi đi theo phần tử, nên người vừa thấy phần tử cũng phải nhận được câu hỏi.
        let mut query = self
            .db
            .prepare_cached("SELECT id FROM question WHERE item=?1")
            .unwrap();
        let asked: Vec<String> = (query.query_map([id], |r| r.get(0)).unwrap())
            .map(Result::unwrap)
            .collect();
        for question in asked {
            let update = "UPDATE question SET seq=?2 WHERE id=?1";
            self.db
                .execute(update, params![question, self.next_seq()])
                .unwrap();
        }
    }

    fn put(&self, account: &str, id: &str, row: &Row, content: &str, seq: i64) {
        let Row {
            kind,
            root,
            place,
            content_rev,
            place_rev,
            deleted,
        } = row;
        let values = params![
            id,
            kind,
            root,
            place.parent,
            place.order,
            content,
            content_rev,
            place_rev,
            seq,
            deleted,
            account
        ];
        let upsert = "INSERT INTO item VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)
            ON CONFLICT DO UPDATE SET kind=?2,root=?3,parent=?4,position=?5,content=?6,content_rev=?7,place_rev=?8,seq=?9,deleted=?10,changed_by=?11";
        self.db
            .prepare_cached(upsert)
            .unwrap()
            .execute(values)
            .unwrap();
        let version = "INSERT INTO item_version(item,kind,root,parent,position,content,content_rev,place_rev,seq,deleted,changed_by)
            VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)";
        self.db
            .prepare_cached(version)
            .unwrap()
            .execute(values)
            .unwrap();
    }

    pub fn pull(&mut self, account: &str, pull: &Pull) -> Reply<Page> {
        if pull.epoch != self.epoch() {
            return Reply::Forked;
        }
        let at = pull.after;
        let limit = pull.limit.unwrap_or(500) as i64;
        let now = self.view(account);
        let floor: i64 = self
            .db
            .query_row("SELECT floor FROM meta", [], |r| r.get(0))
            .unwrap();
        let from = if broken("moc-don") {
            if pull.began.is_some() && at == 0 {
                floor
            } else {
                at
            }
        } else {
            pull.began.unwrap_or(at)
        };
        if pull.view != now || from < floor {
            self.resyncs += 1;
            return Reply::Resync {
                view: now,
                seq: self.seq(),
            };
        }
        let query = format!("SELECT {REMOTE} FROM item WHERE seq>?1 ORDER BY seq LIMIT ?2");
        let mut query = self.db.prepare_cached(&query).unwrap();
        let mut rows: Vec<Remote> = (query.query_map(params![at, limit + 1], remote).unwrap())
            .map(Result::unwrap)
            .collect();
        let more = rows.len() as i64 > limit;
        rows.truncate(limit as usize);
        let next = if more {
            rows.last().unwrap().seq
        } else {
            self.seq()
        };
        let mut items = vec![];
        let query = "SELECT item,root FROM item_left WHERE seq>?1 AND seq<=?2";
        let mut query = self.db.prepare_cached(query).unwrap();
        let left = query.query_map(params![at, next], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        });
        for (id, old) in left.unwrap().map(Result::unwrap) {
            let root = row(&self.db, &id).unwrap().root;
            if self.can(account, &old) != Can::Nothing && self.can(account, &root) == Can::Nothing {
                self.unseen += 1;
                items.push(News { id, item: None });
            }
        }
        for found in rows
            .into_iter()
            .filter(|r| self.can(account, &r.root) != Can::Nothing)
        {
            assert!(
                found.deleted || self.true_root(&found.id) == found.root,
                "cột root sai"
            );
            items.push(News {
                id: found.id.clone(),
                item: Some(found),
            });
        }
        let query =
            "SELECT id,item,fields,mine,theirs,seq,settled FROM question WHERE seq>?1 AND seq<=?2";
        let mut query = self.db.prepare_cached(query).unwrap();
        let questions = (query.query_map(params![at, next], question).unwrap())
            .map(Result::unwrap)
            .filter(|q| self.can(account, &row(&self.db, &q.item).unwrap().root) != Can::Nothing)
            .collect();
        Reply::Fine(Page {
            items,
            questions,
            next,
            more,
        })
    }

    /// Phần tử lúc server ở số thứ tự `seq`. Không biết và không được thấy trông như nhau.
    pub fn at(&self, account: &str, at: &At) -> Reply<Vec<News>> {
        if at.epoch != self.epoch() {
            return Reply::Forked;
        }
        let hidden = |root: &str| self.can(account, root) == Can::Nothing;
        let news = at.ids.iter().map(|id| {
            let query = "SELECT item,kind,root,parent,position,content,content_rev,place_rev,deleted,seq,changed_by
                FROM item_version WHERE item=?1 AND seq<=?2 ORDER BY seq DESC LIMIT 1";
            let found = (self.db.prepare_cached(query).unwrap())
                .query_row(params![id, at.seq], remote)
                .optional()
                .unwrap();
            let is_hidden = row(&self.db, id).is_some_and(|row| hidden(&row.root))
                || found.as_ref().is_some_and(|found| hidden(&found.root));
            News { id: id.clone(), item: found.filter(|_| !is_hidden) }
        });
        Reply::Fine(news.collect())
    }

    /// Bỏ dấu vết của những thứ đã xóa lâu. Máy vắng từ trước đó phải kéo lại từ đầu.
    pub fn forget_deleted(&self, before: i64) {
        self.db
            .execute("DELETE FROM question WHERE settled=1 AND seq<=?1", [before])
            .unwrap();
        let items = "DELETE FROM item WHERE deleted=1 AND seq<=?1 AND NOT EXISTS(SELECT 1 FROM question q WHERE q.item=item.id)";
        self.db.execute(items, [before]).unwrap();
        // Bản cũ: mỗi phần tử giữ lại bản cuối trước mốc, bỏ hết của phần tử đã quên.
        let prune = i64::from(!broken("khong-don"));
        let versions = "DELETE FROM item_version AS v WHERE ?2 AND (NOT EXISTS(SELECT 1 FROM item i WHERE i.id=v.item)
            OR (v.seq<=?1 AND EXISTS(SELECT 1 FROM item_version n WHERE n.item=v.item AND n.seq>v.seq AND n.seq<=?1)))";
        self.db.execute(versions, [before, prune]).unwrap();
        self.db
            .execute(
                "DELETE FROM item_left WHERE seq<=?1 OR item NOT IN (SELECT id FROM item)",
                [before],
            )
            .unwrap();
        // Quyền ghi cho một phần tử đã quên thì quên theo, kẻo nó áp vào phần tử được tạo lại cùng ID.
        self.db
            .execute(
                "DELETE FROM grants WHERE root NOT IN (SELECT id FROM item)",
                [],
            )
            .unwrap();
        self.db
            .execute("UPDATE meta SET floor=max(floor,?1)", [before])
            .unwrap();
    }

    pub fn all(&self) -> Vec<Remote> {
        let query = format!("SELECT {REMOTE} FROM item ORDER BY seq");
        let mut query = self.db.prepare_cached(&query).unwrap();
        query
            .query_map([], remote)
            .unwrap()
            .map(Result::unwrap)
            .collect()
    }

    pub fn questions(&self) -> Vec<Question> {
        let query = "SELECT id,item,fields,mine,theirs,seq,settled FROM question WHERE settled=0";
        let mut query = self.db.prepare_cached(query).unwrap();
        query
            .query_map([], question)
            .unwrap()
            .map(Result::unwrap)
            .collect()
    }

    pub fn root_of(&self, id: &str) -> String {
        row(&self.db, id).unwrap().root
    }

    /// Đi ngược lên cha để biết phần tử ngoài cùng, không tin cột `root`.
    pub fn true_root(&self, id: &str) -> String {
        let mut at = id.to_owned();
        while let Some(parent) = row(&self.db, &at).unwrap().place.parent {
            at = parent;
        }
        at
    }
}
