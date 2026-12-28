//! Chuỗi thao tác ngẫu nhiên trên nhiều máy, và ba điều phải đúng ở cuối: mọi máy giống server,
//! không chữ nào mất mà không ai được hỏi, và server không xóa thứ không ai bấm xóa.

use std::{
    collections::{BTreeSet, HashSet},
    path::Path,
    sync::{
        Mutex,
        atomic::{AtomicU64, AtomicUsize, Ordering},
    },
};

use s1post_store::Content;
use s1post_sync::{Call, Engine, GLOBALS, Heard, MANIFEST, Node, Notes, Snapshot, Step, top_down};
use s1post_wire::Outcome;
use serde_json::{Value, json};

use crate::{
    files::Files,
    mem::{Mem, User, canonical, kind_of, text},
    server::{Can, Reply, Role, Server},
};

pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    pub fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
}

#[derive(Default, Clone, Debug)]
pub struct Tally {
    pub words: usize,
    pub crashes: usize,
    pub rolled_back: usize,
    pub answered: usize,
    pub questions: usize,
    pub notes: Notes,
    pub settle_steps: usize,
}

#[derive(Clone, Copy, Default)]
pub struct Setup {
    pub machines: usize,
    pub actions: usize,
    /// File kho trên server bị chép lùi, không qua lệnh khôi phục.
    pub roll_back: bool,
    /// Quyền của từng người trên từng collection đổi liên tục, kể cả mất cả workspace.
    pub rights: bool,
    /// Mỗi máy ít được nối mạng, nên gói đẩy dài.
    pub mostly_offline: bool,
}

impl Setup {
    pub fn named(kind: &str) -> Self {
        Self {
            machines: 3,
            actions: 40,
            rights: matches!(kind, "rights" | "both"),
            roll_back: matches!(kind, "back" | "both"),
            ..Self::default()
        }
    }
}

pub struct Words {
    count: usize,
    ids: u64,
    /// File hỏng không còn ở chỗ cũ thì chữ của nó phải nằm trong đồ đã cất, không được coi là đã xóa.
    strict: bool,
    /// Chữ đã thật sự nằm trong một file ở một máy.
    wrote: HashSet<String>,
    /// Chữ bị thay hoặc xóa bởi người đang nhìn thấy nó.
    replaced: HashSet<String>,
}

impl Words {
    /// ID sinh từ số đếm, để cùng một seed cho lại đúng một chuỗi.
    fn new_id(&mut self) -> String {
        self.ids += 1;
        let (high, low) = (Rng(self.ids).next(), Rng(self.ids ^ 0xABCD).next());
        uuid::Uuid::from_u64_pair(high, low).to_string()
    }
    fn new_word(&mut self) -> String {
        self.count += 1;
        format!("tu{}z", self.count)
    }
    fn wrote(&mut self, content: &Content) {
        self.wrote.extend(words(&text(content)));
    }
    fn gone(&mut self, old: &str, new: &str) {
        let kept = words(new);
        self.replaced
            .extend(words(old).into_iter().filter(|word| !kept.contains(word)));
    }
}

pub fn words(text: &str) -> BTreeSet<String> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| {
            w.len() > 3
                && w.starts_with("tu")
                && w.ends_with('z')
                && w[2..w.len() - 1].bytes().all(|b| b.is_ascii_digit())
        })
        .map(Into::into)
        .collect()
}

const NAMES: [&str; 4] = ["Đăng nhập", "Lấy sách", "Tạo đơn", "Danh sách"];

fn fresh(rng: &mut Rng, kind: &str, words: &mut Words) -> Content {
    let mut doc = json!({ "kind": kind, "name": NAMES[rng.below(4)] });
    match kind {
        "request" => {
            doc["url"] = format!("https://a.test/{}", words.new_word()).into();
            doc["headers"] = json!([{ "name": "Accept", "value": "a" }, { "name": "X-A", "value": words.new_word() }]);
        }
        "environment" => doc["variables"] = json!([{ "name": "host", "value": words.new_word() }]),
        _ => doc["description"] = words.new_word().into(),
    }
    canonical(doc)
}

fn is_item(kind: &str) -> bool {
    matches!(kind, "request" | "websocket")
}

fn change(rng: &mut Rng, content: &Content, words: &mut Words) -> Content {
    let kind = kind_of(content).to_owned();
    let mut doc = Value::Object(content.clone());
    if kind == "workspace" {
        let word = words.new_word();
        let key = if rng.chance(30) {
            "name"
        } else {
            "description"
        };
        doc[key] = format!("Nhóm {word}").into();
        return doc.as_object().unwrap().clone();
    }
    // Đổi loại tại chỗ, giữ những phần hai loại cùng có.
    if is_item(&kind) && rng.chance(12) {
        let other = if kind == "request" {
            "websocket"
        } else {
            "request"
        };
        let kept = json!({ "kind": other, "name": doc["name"], "url": doc["url"], "headers": doc["headers"], "description": doc["description"] });
        let kept = kept
            .as_object()
            .unwrap()
            .iter()
            .filter(|(_, v)| !v.is_null());
        return canonical(Value::Object(
            kept.map(|(k, v)| (k.clone(), v.clone())).collect(),
        ));
    }
    let list = if is_item(&kind) {
        "headers"
    } else {
        "variables"
    };
    let word = words.new_word();
    match rng.below(9) {
        0 | 1 if is_item(&kind) => doc["url"] = format!("https://a.test/{word}").into(),
        2 => doc["name"] = NAMES[rng.below(4)].into(),
        3 => doc["name"] = format!("Tên {word}").into(),
        4 if kind == "request" => {
            doc["scripts"] = json!({ "beforeRequest": format!("// {word}\nlet a = 1;") })
        }
        n @ 5..=8 if (is_item(&kind) || kind == "environment") && doc[list].is_array() => {
            let rows = doc[list].as_array_mut().unwrap();
            let at = rng.below(rows.len());
            match n {
                5 => rows.insert(
                    at,
                    json!({ "name": format!("X-{}", rng.below(6)), "value": word }),
                ),
                6 if !rows.is_empty() => rows[at]["value"] = word.into(),
                7 if !rows.is_empty() => drop(rows.remove(at)),
                _ if rows.len() > 1 => rows.swap(0, at),
                _ => doc["description"] = word.into(),
            }
        }
        _ => doc["description"] = Value::from(word),
    }
    canonical(doc)
}

fn act<U: User>(
    rng: &mut Rng,
    disk: &mut U,
    words: &mut Words,
    spoiled: &mut Vec<(String, Content)>,
) {
    let tree = disk.tree();
    let ids: Vec<&String> = (tree.iter())
        .filter(|(id, n)| !n.broken && *id != MANIFEST)
        .map(|(id, _)| id)
        .collect();
    let groups: Vec<&String> = (ids.iter())
        .filter(|id| matches!(tree[**id].kind.as_str(), "collection" | "folder"))
        .copied()
        .collect();
    let inside = |id: &str, target: &str| {
        let mut up = Some(target.to_owned());
        while let Some(at) = up {
            if at == id {
                return true;
            }
            up = tree.get(&at).and_then(|n| n.place.parent.clone());
        }
        false
    };
    let dice = rng.below(100);
    if rng.chance(3) {
        let old = &tree[MANIFEST].content;
        let new = change(rng, old, words);
        words.gone(&text(old), &text(&new));
        words.wrote(&new);
        disk.edit(MANIFEST, &new);
        return;
    }
    if ids.is_empty() || groups.is_empty() || dice < 5 {
        let kind = if rng.chance(70) || groups.is_empty() {
            "collection"
        } else {
            "environment"
        };
        let content = fresh(rng, kind, words);
        words.wrote(&content);
        disk.create(&words.new_id(), None, rng.below(3), &content);
        return;
    }
    let id = ids[rng.below(ids.len())].clone();
    match dice {
        5..20 => {
            let kind = if rng.chance(35) { "folder" } else { "request" };
            let content = fresh(rng, kind, words);
            words.wrote(&content);
            let parent = groups[rng.below(groups.len())];
            disk.create(&words.new_id(), Some(parent), rng.below(5), &content);
        }
        20..62 => {
            let old = &tree[&id].content;
            let new = change(rng, old, words);
            words.gone(&text(old), &text(&new));
            words.wrote(&new);
            disk.edit(&id, &new);
        }
        62..82 => {
            let kind = tree[&id].kind.as_str();
            if is_item(kind) || kind == "folder" {
                let parent = groups[rng.below(groups.len())];
                if !inside(&id, parent) {
                    disk.relocate(&id, Some(parent), rng.below(5));
                }
            } else if id != GLOBALS {
                disk.relocate(&id, None, rng.below(3));
            }
        }
        82..92 => {
            for (at, node) in &tree {
                if inside(&id, at) {
                    words.gone(&text(&node.content), "");
                }
            }
            for (_, content) in spoiled.extract_if(.., |(at, _)| {
                tree.get(at).is_some_and(|n| n.broken) && inside(&id, at)
            }) {
                words.gone(&text(&content), "");
            }
            disk.remove(&id);
        }
        92..95 => {
            spoiled.push((id.clone(), tree[&id].content.clone()));
            disk.spoil(&id);
        }
        _ => {
            if !spoiled.is_empty() {
                let (id, content) = spoiled.swap_remove(rng.below(spoiled.len()));
                if !disk.repair(&id) && (!words.strict || disk.discarded(&id)) {
                    words.gone(&text(&content), "");
                }
            }
        }
    }
}

/// Mạng: mất lúc đi, mất lúc về, tới hai lần, hoặc ổn.
#[derive(Clone, Copy, PartialEq)]
pub enum Net {
    Fine,
    LostGoing,
    LostComing,
    Twice,
}

pub struct Client<U: User> {
    pub name: String,
    pub disk: U,
    pub engine: Engine,
    pub quiet: bool,
    pub notes: Notes,
    page: u32,
    pack: usize,
}

fn reply(server: &mut Server, name: &str, call: &Call) -> Heard {
    match call {
        Call::Push(push) => match server.push(name, push) {
            Reply::Fine(answer) => Heard::Answer(answer),
            Reply::Gone => Heard::Gone,
            _ => Heard::Forked,
        },
        Call::Pull(pull) => match server.pull(name, pull) {
            Reply::Fine(page) => Heard::Page(page),
            Reply::Resync { view, seq } => Heard::Resync { view, seq },
            Reply::Forked => Heard::Forked,
            Reply::Gone => Heard::Gone,
        },
        Call::Chain => Heard::Chain(server.chain()),
        Call::At(at) => match server.at(name, at) {
            Reply::Fine(news) => Heard::Items(news),
            Reply::Gone => Heard::Gone,
            _ => Heard::Forked,
        },
    }
}

impl<U: User> Client<U> {
    pub fn new(name: &str, mut disk: U, page: u32, pack: usize) -> Self {
        let engine = Self::start(&mut disk, page, pack);
        Self {
            name: name.into(),
            disk,
            engine,
            quiet: false,
            notes: Notes::default(),
            page,
            pack,
        }
    }

    fn start(disk: &mut U, page: u32, pack: usize) -> Engine {
        let mut engine = Engine::open(disk).unwrap();
        (engine.page, engine.pack) = (page, pack);
        engine
    }

    /// Máy tắt rồi mở lại: chỉ còn những gì đã ghi và những file đã nằm trên đĩa.
    pub fn reboot(&mut self) {
        self.disk.revive();
        self.engine = Self::start(&mut self.disk, self.page, self.pack);
        self.quiet = false;
    }

    /// `Err` là máy bị tắt ngang giữa lúc ghi.
    pub fn step(&mut self, server: &mut Server, net: Net) -> Result<(), ()> {
        self.quiet = false;
        if net == Net::LostGoing {
            return self.engine.hear(&mut self.disk, Heard::Lost).map_err(drop);
        }
        match self.engine.next_step() {
            Step::Done(report) => {
                let notes = report.notes;
                self.notes.questions += notes.questions;
                self.notes.revived += notes.revived;
                self.notes.place_lost += notes.place_lost;
                self.notes.merged_quietly += notes.merged_quietly;
                self.notes.put_aside += notes.put_aside;
                self.notes.undone += notes.undone;
                self.quiet = true;
                Ok(())
            }
            Step::Stop(_) => Ok(()),
            Step::Call(call) => {
                let mut heard = reply(server, &self.name, &call);
                if net == Net::Twice
                    && let (Call::Push(push), Heard::Answer(first)) = (&call, &heard)
                {
                    let Reply::Fine(again) = server.push(&self.name, push) else {
                        panic!("gửi lại phải được trả lời");
                    };
                    assert_eq!(*first, again, "gửi lại phải nhận đúng câu trả lời cũ");
                }
                if net == Net::LostComing {
                    heard = Heard::Lost;
                }
                self.engine.hear(&mut self.disk, heard).map_err(drop)
            }
        }
    }

    pub fn answer(&mut self, question: &str) {
        self.engine.answer(&mut self.disk, question).unwrap();
    }
}

/// Thứ một người được thấy trên server.
fn seen_by(server: &Server, name: &str) -> Snapshot {
    let alive = server.all().into_iter().filter(|r| !r.deleted);
    alive
        .filter(|r| server.can(name, &server.true_root(&r.id)) != Can::Nothing)
        .map(|r| {
            let node = Node {
                kind: r.kind,
                place: r.place,
                content: r.content,
                broken: false,
            };
            (r.id, node)
        })
        .collect()
}

fn differ(a: &Snapshot, b: &Snapshot) -> String {
    let mut out = String::new();
    for id in a.keys().chain(b.keys()).collect::<BTreeSet<_>>() {
        if a.get(id) != b.get(id) {
            out += &format!("{id}\n  máy    {:?}\n  server {:?}\n", a.get(id), b.get(id));
        }
    }
    out
}

/// `ID=<đầu ID>` in mỗi lần chỗ nằm của phần tử đó đổi, để hiểu một chuỗi hỏng.
fn trace<U: User>(what: &str, clients: &mut [Client<U>], server: &Server, last: &mut String) {
    let Ok(only) = std::env::var("ID") else {
        return;
    };
    let mut now = String::new();
    for client in clients {
        let name = &client.name;
        let state = client.engine.state();
        for (id, node) in client
            .disk
            .tree()
            .iter()
            .filter(|(id, _)| id.starts_with(&only))
        {
            now += &format!(
                "  {name} file {id} hỏng={} {}\n",
                node.broken,
                text(&node.content)
            );
        }
        for (id, base) in state.base.iter().filter(|(id, _)| id.starts_with(&only)) {
            now += &format!(
                "  {name} nền {id} {}/{} xóa={}\n",
                base.content_rev, base.place_rev, base.deleted
            );
        }
        let dirty = (&state.view, state.cursor, state.seen);
        let marks = [
            (
                "chờ ghép",
                state.held.keys().any(|id| id.starts_with(&only)),
            ),
            (
                "từ chối",
                state.refused.keys().any(|id| id.starts_with(&only)),
            ),
            (
                "đã có chỗ khác",
                state.taken.iter().any(|id| id.starts_with(&only)),
            ),
            (
                "hoàn lại",
                state.undo.iter().any(|id| id.starts_with(&only)),
            ),
            (
                "đang ghi",
                state.applying.keys().any(|id| id.starts_with(&only)),
            ),
        ];
        for (mark, on) in marks {
            if on {
                now += &format!("  {name} {mark}\n");
            }
        }
        let ops = state.outbox.iter().flat_map(|push| &push.ops);
        for op in ops.filter(|op| op.id.starts_with(&only)) {
            now += &format!("  {name} gói xóa={} nền={:?}\n", op.delete, op.base_content);
        }
        now += &format!(
            "  {name} dấu={:?} con trỏ={} thấy={}\n",
            dirty.0, dirty.1, dirty.2
        );
    }
    for r in server.all().iter().filter(|r| r.id.starts_with(&only)) {
        now += &format!(
            "  SERVER {} {}/{} xóa={} seq={} root={}\n",
            r.id, r.content_rev, r.place_rev, r.deleted, r.seq, r.root
        );
        for n in 0..3 {
            let who = format!("nguoi-{n}");
            now += &format!("  SERVER {who} quyền {:?}\n", server.can(&who, &r.root));
        }
    }
    if now != *last {
        println!("--- {what}");
        for line in last.lines().filter(|l| !now.lines().any(|n| n == *l)) {
            println!("  - {}", line.trim());
        }
        for line in now.lines().filter(|l| !last.lines().any(|n| n == *l)) {
            println!("  + {}", line.trim());
        }
        *last = now;
    }
}

/// Trả về lỗi kèm mô tả khi một trong các điều phải đúng lại sai.
pub fn run<U: User>(
    seed: u64,
    setup: &Setup,
    mut make: impl FnMut(usize) -> U,
) -> Result<Tally, String> {
    let mut rng = Rng(seed);
    let mut server = Server::new();
    let mut tally = Tally::default();
    let mut words = Words {
        count: 0,
        ids: seed << 20,
        strict: setup.rights,
        wrote: HashSet::new(),
        replaced: HashSet::new(),
    };
    let page = 1 + rng.below(6) as u32;
    let small_packs = rng.chance(50);
    let mut clients: Vec<Client<U>> = (0..setup.machines)
        .map(|n| {
            let pack = if small_packs { 1 + rng.below(6) } else { 500 };
            Client::new(&format!("nguoi-{n}"), make(n), page, pack)
        })
        .collect();
    let mut spoiled = vec![vec![]; setup.machines];
    let mut removed: HashSet<String> = HashSet::new();
    let mut copy: Option<Vec<u8>> = None;
    let mut copy_at = rng.below(setup.actions);
    // Mỗi máy có lúc dài không mạng.
    let mut offline = vec![0usize; setup.machines];
    let mut last = String::new();
    let mut banned = vec![false; setup.machines];
    for at in 0..setup.actions {
        let who = rng.below(setup.machines);
        let before: HashSet<String> = clients[who].disk.tree().into_keys().collect();
        if rng.chance(20)
            && let Some(content) = clients[who].disk.take_aside()
        {
            // Mở lại thứ đã cất vào một collection của mình.
            let home = canonical(json!({ "kind": "collection", "name": "Của tôi" }));
            let id = words.new_id();
            clients[who].disk.create(&id, None, 0, &home);
            clients[who]
                .disk
                .create(&words.new_id(), Some(&id), 0, &content);
            words.wrote(&content);
        }
        let open: Vec<_> = (clients[who].engine.state().questions.values())
            .filter(|asking| !asking.question.settled)
            .map(|asking| asking.question.clone())
            .collect();
        if !open.is_empty() && rng.chance(30) {
            let q = &open[rng.below(open.len())];
            // Để nguyên bản đang có, hoặc lấy hẳn một trong hai bản.
            let here = clients[who]
                .disk
                .tree()
                .get(&q.item)
                .filter(|n| !n.broken)
                .map(|n| n.content.clone());
            let new = match rng.below(3) {
                0 => here.clone(),
                1 => here.as_ref().map(|_| q.mine.clone()),
                _ => here.as_ref().map(|_| q.theirs.clone()),
            };
            let seen = format!(
                "{} {} {}",
                here.as_ref().map(text).unwrap_or_default(),
                text(&q.mine),
                text(&q.theirs)
            );
            words.gone(&seen, &new.as_ref().map(text).unwrap_or_default());
            if let Some(new) = new.filter(|new| Some(new) != here.as_ref()) {
                clients[who].disk.edit(&q.item, &new);
            }
            clients[who].answer(&q.id);
            tally.answered += 1;
        }
        if rng.chance(6) && !before.contains(GLOBALS) {
            let content = fresh(&mut rng, "environment", &mut words);
            words.wrote(&content);
            clients[who].disk.create(GLOBALS, None, 0, &content);
        }
        act(
            &mut rng,
            &mut clients[who].disk,
            &mut words,
            &mut spoiled[who],
        );
        let after: HashSet<String> = clients[who].disk.tree().into_keys().collect();
        removed.extend(before.difference(&after).cloned());
        trace(
            &format!("việc {at} máy {who}"),
            &mut clients,
            &server,
            &mut last,
        );
        if setup.rights && rng.chance(25) {
            let roots: Vec<String> = (server.all().into_iter())
                .filter(|r| r.place.parent.is_none() && r.id != MANIFEST)
                .map(|r| r.id)
                .collect();
            // Người số 0 luôn thấy hết, như chủ server.
            let name = format!("nguoi-{}", 1 + rng.below(setup.machines - 1));
            let out = banned[name["nguoi-".len()..].parse::<usize>().unwrap()];
            match rng.below(8) {
                _ if out => {}
                0 => server.join(&name, Role::Editor),
                1 => server.join(&name, Role::Viewer),
                can if !roots.is_empty() => {
                    let root = &roots[rng.below(roots.len())];
                    let can = [Can::Nothing, Can::See, Can::Write][can % 3];
                    server.grant(&name, root, can);
                }
                _ => {}
            }
            // Được vào lại thì người dùng bấm đồng bộ tiếp.
            let n: usize = name["nguoi-".len()..].parse().unwrap();
            if !banned[n] && server.enters(&name) {
                clients[n].engine.resume();
            }
        }
        if setup.rights && rng.chance(5) {
            // Bị mời ra khỏi workspace, hoặc được mời lại.
            let n = 1 + rng.below(setup.machines - 1);
            banned[n] = !banned[n];
            if banned[n] {
                server.remove(&clients[n].name);
            } else {
                server.join(&clients[n].name, Role::Editor);
                clients[n].engine.resume();
            }
        }
        if setup.rights && rng.chance(4) {
            server.forget_deleted(server.seq() - rng.below(6) as i64);
        }
        if setup.roll_back && rng.chance(10) {
            server.start();
        }
        if setup.roll_back && at == copy_at {
            match copy.take() {
                None => copy = Some(server.copy()),
                Some(bytes) => {
                    server.put_back(&bytes);
                    tally.rolled_back += 1;
                }
            }
            copy_at = at + 1 + rng.below(12);
        }
        for n in 0..setup.machines {
            if offline[n] > 0 {
                offline[n] -= 1;
                continue;
            }
            if rng.chance(if setup.mostly_offline { 60 } else { 8 }) {
                offline[n] = 1 + rng.below(15);
                continue;
            }
            for _ in 0..rng.below(4) {
                let net = match rng.below(20) {
                    0 | 1 => Net::LostGoing,
                    2 | 3 => Net::LostComing,
                    4 | 5 => Net::Twice,
                    _ => Net::Fine,
                };
                let fuse = rng.chance(15).then(|| rng.below(4));
                clients[n].disk.set_fuse(fuse);
                let crashed = clients[n].step(&mut server, net).is_err();
                clients[n].disk.set_fuse(None);
                if crashed || rng.chance(2) {
                    tally.crashes += 1;
                    clients[n].disk.revive();
                    if rng.chance(25) {
                        // Sửa file bằng trình soạn thảo ngoài lúc app đang tắt.
                        let before: HashSet<String> = clients[n].disk.tree().into_keys().collect();
                        act(&mut rng, &mut clients[n].disk, &mut words, &mut spoiled[n]);
                        let after: HashSet<String> = clients[n].disk.tree().into_keys().collect();
                        removed.extend(before.difference(&after).cloned());
                    }
                    clients[n].reboot();
                }
                trace(
                    &format!("bước {at} máy {n} mạng={} tắt={crashed}", net as u8),
                    &mut clients,
                    &server,
                    &mut last,
                );
            }
        }
    }
    for ((client, spoiled), banned) in clients.iter_mut().zip(&mut spoiled).zip(banned) {
        for (id, content) in spoiled.drain(..) {
            if !client.disk.repair(&id) && (!words.strict || client.disk.discarded(&id)) {
                words.gone(&text(&content), "");
            }
        }
        if banned || !server.enters(&client.name) {
            server.join(&client.name, Role::Editor);
        }
        // Người bị dừng vì mất quyền bấm đồng bộ tiếp. Kho bị chép lùi cũng trả lại quyền cũ, nên
        // không biết trước được ai đang dừng.
        client.engine.resume();
    }
    // Ai đang chỉ được xem thì cho sửa, để bản đang giữ ở máy đi được. Ai không thấy thì vẫn không thấy.
    server.let_viewers_write();
    // Có mạng lại, không ai sửa nữa: phải tự yên.
    let mut calm = 0;
    while calm < 2 {
        tally.settle_steps += 1;
        if tally.settle_steps > 100 {
            return Err(format!("seed {seed}: không yên"));
        }
        let mut all = true;
        for client in &mut clients {
            for _ in 0..200 {
                let _ = client.step(&mut server, Net::Fine);
                trace(
                    &format!("cuối {}", client.name),
                    std::slice::from_mut(client),
                    &server,
                    &mut last,
                );
                if client.quiet {
                    break;
                }
            }
            all &= client.quiet;
        }
        calm = if all { calm + 1 } else { 0 };
        // Yên cả vòng mới tính, vì máy đi sau có thể vừa gửi thêm.
        let cursors: BTreeSet<i64> = clients.iter().map(|c| c.engine.state().cursor).collect();
        if cursors.len() > 1 {
            calm = 0;
        }
    }
    verify(
        seed,
        &mut server,
        &mut clients,
        &words,
        &removed,
        &mut tally,
    )?;
    // Gửi lại mọi gói đã nhận: không dòng nào đổi.
    if tally.rolled_back == 0 && !setup.roll_back && !setup.rights {
        let log = std::mem::take(&mut server.log);
        let epoch = server.chain().last().unwrap().id.clone();
        let before = server.seq();
        for round in 0..2 {
            for (name, push, answer) in &log {
                let mut push = push.clone();
                push.epoch.clone_from(&epoch);
                if round == 1 {
                    let done = push
                        .ops
                        .iter()
                        .zip(&answer.ops)
                        .filter(|(_, a)| matches!(a, Outcome::Done { .. }));
                    push.ops = done.map(|(op, _)| op.clone()).collect();
                    push.questions.clear();
                }
                let _ = server.push(name, &push);
            }
            if server.seq() != before {
                return Err(format!("seed {seed}: gửi lại lượt {round} làm đổi dữ liệu"));
            }
            server.forget_answers();
        }
    }
    Ok(tally)
}

fn verify<U: User>(
    seed: u64,
    server: &mut Server,
    clients: &mut [Client<U>],
    words: &Words,
    removed: &HashSet<String>,
    tally: &mut Tally,
) -> Result<(), String> {
    for r in server.all().iter().filter(|r| !r.deleted) {
        if server.true_root(&r.id) != r.root {
            return Err(format!("seed {seed}: cột root sai ở {}", r.id));
        }
    }
    let mut live = BTreeSet::new();
    let mut asked = BTreeSet::new();
    let mut aside = BTreeSet::new();
    for client in clients.iter_mut() {
        let mut tree = client.disk.tree();
        let kept = seen_by(server, &client.name);
        live.extend(tree.values().flat_map(|n| self::words(&text(&n.content))));
        // Thứ server từ chối thì ở lại máy, thôi gửi: hai ID cố định mà người này không được thấy bản
        // của server, và với khách là collection tự tạo cùng mọi thứ trong đó.
        let refused = &client.engine.state().refused;
        let guest = !server.creates(&client.name);
        let local = |id: &str| {
            let mut at = Some(id.to_owned());
            while let Some(id) = at {
                if refused.contains_key(&id) && (guest || id == GLOBALS) {
                    return true;
                }
                at = tree.get(&id).and_then(|node| node.place.parent.clone());
            }
            false
        };
        let stays: Vec<String> = (tree.keys())
            .filter(|id| !kept.contains_key(*id) && local(id))
            .cloned()
            .collect();
        tree.retain(|id, _| !stays.contains(id));
        if tree != kept {
            return Err(format!(
                "seed {seed}: {} khác server\n{}",
                client.name,
                differ(&tree, &kept)
            ));
        }
        if top_down(&tree).len() != tree.len() {
            return Err(format!("seed {seed}: cây có vòng hoặc mồ côi"));
        }
        aside.extend(self::words(&client.disk.aside()));
        let questions = &client.engine.state().questions;
        let sent: BTreeSet<&String> = (questions.iter())
            // Câu hỏi về thứ chỉ nằm ở máy này thì chờ cùng nó.
            .filter(|(_, a)| !a.question.settled && !a.own && !stays.contains(&a.question.item))
            .map(|(id, _)| id)
            .collect();
        let all = server.questions();
        let visible = |q: &&s1post_wire::Question| {
            server.can(&client.name, &server.root_of(&q.item)) != Can::Nothing
                && !stays.contains(&q.item)
        };
        let wanted: BTreeSet<&String> = all.iter().filter(visible).map(|q| &q.id).collect();
        if sent != wanted {
            return Err(format!(
                "seed {seed}: {} không thấy đúng câu hỏi: {sent:?} {wanted:?}",
                client.name
            ));
        }
        for asking in questions.values().filter(|a| !a.question.settled) {
            asked.extend(self::words(&text(&asking.question.mine)));
            asked.extend(self::words(&text(&asking.question.theirs)));
        }
    }
    for word in &words.wrote {
        tally.words += 1;
        let kept = live.contains(word)
            || words.replaced.contains(word)
            || asked.contains(word)
            || aside.contains(word);
        if !kept {
            return Err(format!("seed {seed}: mất chữ {word} mà không ai hỏi"));
        }
    }
    for r in server.all().iter().filter(|r| r.deleted) {
        if !removed.contains(&r.id) {
            return Err(format!(
                "seed {seed}: server xóa {} mà không ai bấm xóa",
                r.id
            ));
        }
    }
    tally.questions += server.questions().len();
    for client in clients {
        let notes = &client.notes;
        tally.notes.merged_quietly += notes.merged_quietly;
        tally.notes.revived += notes.revived;
        tally.notes.place_lost += notes.place_lost;
        tally.notes.put_aside += notes.put_aside;
        tally.notes.undone += notes.undone;
        tally.notes.questions += notes.questions;
    }
    Ok(())
}

/// Một chuỗi trên máy trong bộ nhớ, hoặc trên file thật ở `dir`.
pub fn one(seed: u64, setup: &Setup, dir: Option<&Path>) -> Result<Tally, String> {
    let run = std::panic::AssertUnwindSafe(|| match dir {
        None => run(seed, setup, |_| Mem::new()),
        Some(dir) => {
            let dir = dir.join(seed.to_string());
            let out = run(seed, setup, |n| Files::new(&dir.join(format!("may-{n}"))));
            let _ = std::fs::remove_dir_all(&dir);
            out
        }
    });
    std::panic::catch_unwind(run).unwrap_or_else(|_| Err(format!("seed {seed}: panic")))
}

/// Chạy `count` chuỗi trên mọi nhân, dừng sớm khi có chuỗi hỏng.
pub fn many(kind: &str, count: u64, dir: Option<&Path>) {
    let next = AtomicU64::new(1);
    let bad = Mutex::new(vec![]);
    let failed = AtomicUsize::new(0);
    let total = Mutex::new(Tally::default());
    let setup = Setup::named(kind);
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let seed = next.fetch_add(1, Ordering::Relaxed);
                    if seed > count || failed.load(Ordering::Relaxed) > 2 {
                        return;
                    }
                    match one(seed, &setup, dir) {
                        Ok(tally) => {
                            let mut total = total.lock().unwrap();
                            total.words += tally.words;
                            total.crashes += tally.crashes;
                            total.rolled_back += tally.rolled_back;
                            total.answered += tally.answered;
                            total.questions += tally.questions;
                            total.notes.merged_quietly += tally.notes.merged_quietly;
                            total.notes.revived += tally.notes.revived;
                            total.notes.put_aside += tally.notes.put_aside;
                            total.settle_steps = total.settle_steps.max(tally.settle_steps);
                        }
                        Err(why) => {
                            failed.fetch_add(1, Ordering::Relaxed);
                            bad.lock().unwrap().push(why);
                        }
                    }
                }
            });
        }
    });
    let bad = bad.into_inner().unwrap();
    let total = total.into_inner().unwrap();
    println!("{kind}: {total:?}");
    let shown: Vec<String> = bad
        .iter()
        .take(2)
        .map(|why| why.chars().take(3000).collect())
        .collect();
    assert!(bad.is_empty(), "{kind}: {}", shown.join("\n"));
    // Bài thử phải thật sự đi qua những chỗ khó, không thì sạch cũng không nói được gì.
    assert!(
        total.words > 0 && total.answered > 0 && total.crashes > 0,
        "{total:?}"
    );
}

fn count(short: u64) -> u64 {
    let long = std::env::var("S1POST_SIM")
        .ok()
        .and_then(|n| n.parse().ok());
    long.unwrap_or(short)
}

#[test]
fn three_machines_lose_nothing() {
    many("none", count(300), None);
}

#[test]
fn a_server_restored_from_an_old_copy_loses_nothing() {
    many("back", count(300), None);
}

#[test]
fn changing_rights_lose_nothing() {
    many("rights", count(300), None);
}

#[test]
fn changing_rights_and_old_copies_lose_nothing() {
    many("both", count(300), None);
}

#[test]
fn real_files_lose_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let long = std::env::var("S1POST_SIM_FILES")
        .ok()
        .and_then(|n| n.parse().ok());
    many("both", long.unwrap_or(12), Some(dir.path()));
}

/// Chạy lại một chuỗi để tìm lỗi: `S1POST_SIM_ONE=back:1803`, thêm `:files` để dùng file thật.
#[test]
fn replay() {
    let Ok(asked) = std::env::var("S1POST_SIM_ONE") else {
        return;
    };
    let mut parts = asked.split(':');
    let kind = parts.next().unwrap();
    let seed = parts.next().unwrap().parse().unwrap();
    let dir = parts.next().map(|_| tempfile::tempdir().unwrap());
    let done = one(
        seed,
        &Setup::named(kind),
        dir.as_ref().map(|dir| dir.path()),
    );
    println!("{done:?}");
    done.unwrap();
}
