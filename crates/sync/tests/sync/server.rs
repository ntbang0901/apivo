//! Kho thật của `s1post-server` trong bộ nhớ, gọi thẳng hàm, quyền do `s1post-access` trả lời. Chỉ bỏ
//! lớp HTTP, để chạy được rất nhiều chuỗi.

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension, params};
use s1post_access::{Access, Caller, On, Pass, need};
use s1post_server::{
    account::{self, NewAccount, NewCredential, token_hash},
    data::{Blobs, Tx, clean, epoch, open},
    door::error::Trouble,
    sync::{pull::Reading, push, workspaces},
};
use s1post_wire::{Answer, At, Epoch, ErrorCode, News, Page, Pull, Push, Question, Remote};
use serde_json::Value;

const WORKSPACE: &str = "w-1";
const TEAM: &str = "t-1";
const PEOPLE: [&str; 5] = ["an", "binh", "nguoi-0", "nguoi-1", "nguoi-2"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Can {
    Nothing,
    See,
    Write,
}

/// Vai trò trên cả workspace. Người không có vai trò nào ở đây chỉ còn quyền trên từng collection.
#[derive(Clone, Copy)]
pub enum Role {
    Editor,
    Viewer,
}

impl Role {
    fn name(self) -> &'static str {
        match self {
            Self::Editor => "editor",
            Self::Viewer => "viewer",
        }
    }
}

pub enum Reply<T> {
    Forked,
    Resync { view: String, seq: i64 },
    Gone,
    Fine(T),
}

pub struct Server {
    db: Connection,
    blobs: Blobs,
    _dir: tempfile::TempDir,
    /// Tên, ID tài khoản và khóa của từng người.
    people: HashMap<&'static str, (String, [u8; 32])>,
    now: i64,
    pub log: Vec<(String, Push, Answer)>,
}

fn reply<T>(done: Result<T, Trouble>) -> Reply<T> {
    match done {
        Ok(done) => Reply::Fine(done),
        Err(Trouble::Api(error)) if error.code == ErrorCode::Forked => Reply::Forked,
        Err(Trouble::Api(error)) if error.code == ErrorCode::NotFound => Reply::Gone,
        Err(Trouble::Api(error)) if error.code == ErrorCode::Resync => {
            let detail = error.detail.unwrap_or_default();
            Reply::Resync {
                view: detail["view"].as_str().unwrap_or_default().into(),
                seq: detail["seq"].as_i64().unwrap(),
            }
        }
        Err(other) => panic!("server: {other}"),
    }
}

fn connect() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    db.pragma_update(None, "foreign_keys", true).unwrap();
    db
}

impl Server {
    /// Một workspace mà ai cũng sửa được.
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let mut db = connect();
        open::migrate(&mut db, open::SERVER_STEPS).unwrap();
        db.execute_batch(
            "INSERT INTO meta (one, server, seq, floor) VALUES (1, 's', 0, 0);
             INSERT INTO team (id, name) VALUES ('t-1', 'Nhóm');",
        )
        .unwrap();
        let mut made = Self {
            blobs: Blobs::open(dir.path()).unwrap(),
            db,
            _dir: dir,
            people: HashMap::new(),
            now: 1_800_000_000_000,
            log: vec![],
        };
        for name in PEOPLE {
            let new = NewAccount {
                kind: "person",
                team: Some(TEAM),
                login: Some(name),
                name,
            };
            let id = account::create(&made.db, made.now, &new).unwrap();
            let key = NewCredential {
                account: &id,
                kind: "key",
                name: "thử",
                client: None,
                limits: "{}",
                expires_at: None,
            };
            let token = account::issue(&made.db, made.now, &key).unwrap().token;
            made.people.insert(name, (id, token_hash(&token)));
        }
        let owner = made.people["an"].0.clone();
        made.write(|tx| {
            workspaces::create(tx, TEAM, &owner, None, Some(WORKSPACE), "Chung").map(drop)
        })
        .unwrap();
        for name in PEOPLE {
            made.join(name, Role::Editor);
        }
        made.start();
        made
    }

    /// Một việc ghi trong giao dịch riêng, như một việc của luồng ghi.
    fn write<T>(&mut self, work: impl FnOnce(&Tx) -> Result<T, Trouble>) -> Result<T, Trouble> {
        self.now += 1;
        self.db.execute_batch("BEGIN IMMEDIATE").unwrap();
        let done = work(&Tx::new(&self.db, self.now, &self.blobs));
        self.db
            .execute_batch(if done.is_ok() { "COMMIT" } else { "ROLLBACK" })
            .unwrap();
        done
    }

    fn access(&self) -> Access<'_> {
        Access {
            db: &self.db,
            now: self.now,
        }
    }

    fn caller(&self, name: &str) -> Caller {
        self.access().identify(&self.people[name].1).unwrap()
    }

    fn entered(&self, name: &str) -> Result<(Caller, Pass<need::See>), Trouble> {
        let who = self.caller(name);
        let pass = self.access().enter(&who, WORKSPACE)?;
        Ok((who, pass))
    }

    /// Mỗi lần khởi động là một đời mới.
    pub fn start(&mut self) {
        epoch::start(&self.db, self.now).unwrap();
    }

    pub fn copy(&mut self) -> Vec<u8> {
        self.db.serialize("main").unwrap().to_vec()
    }

    /// Có người chép file kho cũ đè lên rồi mở lại.
    pub fn put_back(&mut self, bytes: &[u8]) {
        let mut db = connect();
        db.deserialize_read_exact("main", bytes, bytes.len(), false)
            .unwrap();
        self.db = db;
        if !crate::is_broken("doi") {
            self.start();
        }
    }

    pub fn seq(&self) -> i64 {
        epoch::seq(&self.db).unwrap()
    }

    pub fn chain(&self) -> Vec<Epoch> {
        epoch::chain(&self.db).unwrap()
    }

    fn drop_roles(&self, account: &str, only_root: Option<&str>) {
        let sql = "DELETE FROM role_grant WHERE holder = ?1 AND (?2 IS NULL OR (scope = 'root' AND root = ?2))";
        self.db.execute(sql, params![account, only_root]).unwrap();
    }

    fn add_role(&self, account: &str, root: Option<&str>, role: &str) {
        let scope = if root.is_some() { "root" } else { "workspace" };
        let sql = "INSERT OR REPLACE INTO role_grant (holder, scope, place, root, role, owner, at)
                   VALUES (?1, ?2, ?3, ?4, ?5, ?1, 0)";
        let values = params![account, scope, WORKSPACE, root.unwrap_or_default(), role];
        self.db.execute(sql, values).unwrap();
    }

    /// Cho `name` một vai trò trên cả workspace, bỏ mọi quyền riêng.
    pub fn join(&mut self, name: &str, role: Role) {
        let account = self.people[name].0.clone();
        self.drop_roles(&account, None);
        self.add_role(&account, None, role.name());
    }

    /// Mời ra khỏi workspace.
    pub fn remove(&mut self, name: &str) {
        self.drop_roles(&self.people[name].0, None);
    }

    /// Đổi quyền của `name` trên một collection. Vai trò trên cả workspace chỉ cộng thêm quyền, nên
    /// ai đang là thành viên thì thành khách: giữ quyền cũ trên từng collection đang có, không có gì
    /// trên collection tạo sau này, và không tạo được collection mới.
    pub fn grant(&mut self, name: &str, root: &str, can: Can) {
        let account = self.people[name].0.clone();
        let query = "SELECT role FROM role_grant WHERE holder = ?1 AND scope = 'workspace'";
        let member: Option<String> = (self.db.query_row(query, [&account], |r| r.get(0)))
            .optional()
            .unwrap();
        if let Some(role) = member {
            self.drop_roles(&account, None);
            let query =
                "SELECT id FROM item WHERE parent IS NULL AND deleted = 0 AND kind <> 'workspace'";
            let mut query = self.db.prepare_cached(query).unwrap();
            let roots: Vec<String> = (query.query_map([], |r| r.get(0)).unwrap())
                .map(Result::unwrap)
                .collect();
            for root in roots {
                self.add_role(&account, Some(&root), &role);
            }
        }
        self.drop_roles(&account, Some(root));
        match can {
            Can::Nothing => {}
            Can::See => self.add_role(&account, Some(root), "viewer"),
            Can::Write => self.add_role(&account, Some(root), "editor"),
        }
    }

    /// Ai đang chỉ được xem thì cho sửa.
    pub fn let_viewers_write(&mut self) {
        let sql = "UPDATE OR REPLACE role_grant SET role = 'editor' WHERE role = 'viewer'";
        self.db.execute(sql, []).unwrap();
    }

    /// Còn vào được workspace không: khách không còn quyền trên collection nào thì không.
    pub fn enters(&self, name: &str) -> bool {
        self.entered(name).is_ok()
    }

    /// Người này có tạo được collection mới không.
    pub fn creates(&self, name: &str) -> bool {
        let who = self.caller(name);
        let on = On::Workspace(WORKSPACE);
        self.access().check::<need::Create>(&who, on).is_ok()
    }

    pub fn can(&self, name: &str, root: &str) -> Can {
        let who = self.caller(name);
        let on = On::Item(WORKSPACE, root);
        let access = self.access();
        if access.check::<need::Edit>(&who, on).is_ok() {
            Can::Write
        } else if access.check::<need::See>(&who, on).is_ok() {
            Can::See
        } else {
            Can::Nothing
        }
    }

    pub fn push(&mut self, name: &str, pack: &Push) -> Reply<Answer> {
        let answered = "SELECT 1 FROM push WHERE account = ?1 AND id = ?2";
        let values = [&self.people[name].0, &pack.id];
        let again = self.db.prepare_cached(answered).unwrap().exists(values);
        let done = self
            .entered(name)
            .and_then(|(who, pass)| self.write(|tx| push::push(tx, &who, &pass, pack)));
        if let (false, Ok(answer)) = (again.unwrap(), &done) {
            self.log.push((name.into(), pack.clone(), answer.clone()));
        }
        reply(done)
    }

    /// Quên mọi câu trả lời đã cất, để gửi lại một gói là gói được xét lại.
    pub fn forget_answers(&mut self) {
        self.db.execute("DELETE FROM push", []).unwrap();
    }

    fn read<T>(
        &self,
        name: &str,
        work: impl FnOnce(&Reading) -> Result<T, Trouble>,
    ) -> Result<T, Trouble> {
        let (who, pass) = self.entered(name)?;
        work(&Reading {
            db: &self.db,
            blobs: &self.blobs,
            now: self.now,
            who: &who,
            pass: &pass,
        })
    }

    pub fn pull(&mut self, name: &str, asked: &Pull) -> Reply<Page> {
        let mut asked = asked.clone();
        // Server so mốc dọn với lúc bắt đầu kéo, không so từng trang.
        if crate::is_broken("moc-don") && asked.after != 0 {
            asked.began = None;
        }
        reply(self.read(name, |reading| reading.pull(&asked)))
    }

    pub fn at(&self, name: &str, asked: &At) -> Reply<Vec<News>> {
        reply(self.read(name, |reading| reading.at(asked)))
    }

    pub fn forget_deleted(&mut self, before: i64) {
        self.write(|tx| clean::forget_before(tx, before)).unwrap();
    }

    fn content(&self, blob: &str) -> s1post_wire::Content {
        let bytes = self.blobs.get(&self.db, blob).unwrap().unwrap();
        serde_json::from_slice(&bytes).unwrap()
    }

    pub fn all(&self) -> Vec<Remote> {
        let sql =
            "SELECT id, kind, root, parent, position, content_rev, place_rev, deleted, seq, blob
                   FROM item ORDER BY seq";
        let mut query = self.db.prepare_cached(sql).unwrap();
        let rows = query.query_map([], |r| {
            Ok(Remote {
                id: r.get(0)?,
                kind: r.get(1)?,
                root: r.get(2)?,
                place: s1post_wire::Place {
                    parent: r.get(3)?,
                    order: r.get(4)?,
                },
                content: self.content(&r.get::<_, String>(9)?),
                content_rev: r.get(5)?,
                place_rev: r.get(6)?,
                deleted: r.get(7)?,
                seq: r.get(8)?,
                by: String::new(),
            })
        });
        rows.unwrap().map(Result::unwrap).collect()
    }

    /// Những câu hỏi còn mở.
    pub fn questions(&self) -> Vec<Question> {
        let sql =
            "SELECT id, item, fields, mine, theirs, seq FROM question WHERE settled_at IS NULL";
        let mut query = self.db.prepare_cached(sql).unwrap();
        let read = |text: String| -> Value { serde_json::from_str(&text).unwrap() };
        let rows = query.query_map([], |r| {
            Ok(Question {
                id: r.get(0)?,
                item: r.get(1)?,
                fields: serde_json::from_value(read(r.get(2)?)).unwrap(),
                mine: serde_json::from_value(read(r.get(3)?)).unwrap(),
                theirs: serde_json::from_value(read(r.get(4)?)).unwrap(),
                seq: r.get(5)?,
                settled: false,
                on: 0,
            })
        });
        rows.unwrap().map(Result::unwrap).collect()
    }

    fn parent_of(&self, id: &str) -> Option<String> {
        let query = "SELECT parent FROM item WHERE id = ?1";
        self.db.query_row(query, [id], |r| r.get(0)).unwrap()
    }

    pub fn root_of(&self, id: &str) -> String {
        let query = "SELECT root FROM item WHERE id = ?1";
        self.db.query_row(query, [id], |r| r.get(0)).unwrap()
    }

    /// Đi ngược lên cha để biết phần tử ngoài cùng, không tin cột `root`.
    pub fn true_root(&self, id: &str) -> String {
        let mut at = id.to_owned();
        while let Some(parent) = self.parent_of(&at) {
            at = parent;
        }
        at
    }
}
