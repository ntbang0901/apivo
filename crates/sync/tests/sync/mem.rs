//! Máy người dùng trong bộ nhớ, để chạy được rất nhiều chuỗi.

use std::collections::HashMap;

use s1post_store::{Content, content_of};
use s1post_sync::{Delta, Disk, Node, Snapshot, State, Trouble};
use s1post_wire::Place;
use serde_json::json;

/// Khoảng cách nhỏ để hay hết chỗ chèn, buộc đánh số lại cả dãy như store thật.
const STEP: i64 = 3;

/// Máy bị tắt ngang: mọi việc với đĩa hỏng cho tới khi mở lại.
#[derive(Default)]
pub struct Fuse {
    pub left: Option<usize>,
    pub dead: bool,
}

impl Fuse {
    pub fn alive(&self) -> Result<(), Trouble> {
        match self.dead {
            true => Err(Trouble::Failed("máy đã tắt".into())),
            false => Ok(()),
        }
    }

    pub fn burn(&mut self) -> Result<(), Trouble> {
        match &mut self.left {
            Some(0) => {
                (self.left, self.dead) = (None, true);
            }
            Some(n) => *n -= 1,
            None => {}
        }
        self.alive()
    }
}

#[derive(Default)]
pub struct Mem {
    pub nodes: Snapshot,
    hidden: HashMap<String, Content>,
    trashed: Vec<(String, String)>,
    /// Cất đi vì không còn thấy được. Người dùng mở lại được từ thùng rác.
    aside: Vec<(String, Content)>,
    pub saved: State,
    fuse: Fuse,
}

impl Disk for Mem {
    fn snapshot(&mut self) -> Result<Snapshot, Trouble> {
        self.fuse.alive()?;
        Ok(self.nodes.clone())
    }
    fn put(&mut self, id: &str, node: &Node) -> Result<(), Trouble> {
        self.fuse.burn()?;
        self.nodes.insert(id.into(), node.clone());
        Ok(())
    }
    fn trash(&mut self, id: &str, aside: bool, _: &str) -> Result<(), Trouble> {
        self.fuse.burn()?;
        let node = self.nodes.remove(id).unwrap();
        let content = self.hidden.remove(id).unwrap_or(node.content);
        if aside {
            self.aside.push((id.into(), content));
        } else {
            self.trashed.push((id.into(), text(&content)));
        }
        Ok(())
    }
    fn settle(&mut self) -> Result<(), Trouble> {
        self.fuse.alive()
    }
    fn load(&mut self) -> Result<State, Trouble> {
        self.fuse.alive()?;
        Ok(self.saved.clone())
    }
    fn commit(&mut self, change: &Delta) -> Result<(), Trouble> {
        self.fuse.alive()?;
        change.apply_to(&mut self.saved);
        Ok(())
    }
}

pub fn text(content: &Content) -> String {
    serde_json::to_string(content).unwrap()
}

/// Việc người dùng làm trên một máy.
pub trait User: Disk {
    fn tree(&mut self) -> Snapshot {
        self.snapshot().unwrap()
    }
    fn create(&mut self, id: &str, parent: Option<&str>, index: usize, content: &Content);
    fn edit(&mut self, id: &str, content: &Content);
    fn relocate(&mut self, id: &str, parent: Option<&str>, index: usize);
    fn remove(&mut self, id: &str);
    fn spoil(&mut self, id: &str);
    /// `false` là file không còn ở chỗ cũ.
    fn repair(&mut self, id: &str) -> bool;
    fn set_fuse(&mut self, writes: Option<usize>);
    /// Mở máy lại sau khi bị tắt ngang.
    fn revive(&mut self);
    /// Chính người dùng đã xóa phần tử này.
    fn discarded(&self, id: &str) -> bool;
    /// Mọi chữ đang nằm trong những thứ bị cất đi.
    fn aside(&self) -> String;
    /// Mở lại một thứ đã cất, thành phần tử mới. Trả về nội dung của nó.
    fn take_aside(&mut self) -> Option<Content>;
}

pub fn kind_of(content: &Content) -> &str {
    content["kind"].as_str().unwrap()
}

/// Tên và mô tả ban đầu của workspace, giống nhau ở mọi máy.
pub fn manifest() -> Node {
    let content = json!({ "kind": "workspace", "name": "Thử" });
    Node {
        kind: "workspace".into(),
        place: Place {
            parent: None,
            order: 0,
        },
        content: content.as_object().unwrap().clone(),
        broken: false,
    }
}

impl Mem {
    pub fn new() -> Self {
        let mut made = Self::default();
        made.nodes.insert(s1post_sync::MANIFEST.into(), manifest());
        made
    }

    fn room(&mut self, kind: &str, parent: Option<&str>, index: usize, skip: &str) -> i64 {
        let top = |kind: &str| kind == "environment";
        let mut line: Vec<(i64, String)> = (self.nodes.iter())
            .filter(|(id, n)| {
                *id != skip
                    && *id != s1post_sync::MANIFEST
                    && n.place.parent.as_deref() == parent
                    && top(&n.kind) == top(kind)
            })
            .map(|(id, n)| (n.place.order, id.clone()))
            .collect();
        line.sort();
        let index = index.min(line.len());
        let before = if index == 0 { 0 } else { line[index - 1].0 };
        match line.get(index) {
            None => before + STEP,
            Some(next) if next.0 - before >= 2 => before + (next.0 - before) / 2,
            Some(_) => {
                for (at, (_, id)) in line.iter().enumerate() {
                    let at = at + usize::from(at >= index);
                    self.nodes.get_mut(id).unwrap().place.order = (at as i64 + 1) * STEP;
                }
                (index as i64 + 1) * STEP
            }
        }
    }
}

impl User for Mem {
    fn create(&mut self, id: &str, parent: Option<&str>, index: usize, content: &Content) {
        let kind = kind_of(content).to_owned();
        let order = self.room(&kind, parent, index, id);
        let place = Place {
            parent: parent.map(Into::into),
            order,
        };
        let node = Node {
            kind,
            place,
            content: content.clone(),
            broken: false,
        };
        self.nodes.insert(id.into(), node);
    }
    fn edit(&mut self, id: &str, content: &Content) {
        let node = self.nodes.get_mut(id).unwrap();
        node.kind = kind_of(content).to_owned();
        node.content = content.clone();
    }
    fn relocate(&mut self, id: &str, parent: Option<&str>, index: usize) {
        let kind = self.nodes[id].kind.clone();
        let order = self.room(&kind, parent, index, id);
        self.nodes.get_mut(id).unwrap().place = Place {
            parent: parent.map(Into::into),
            order,
        };
    }
    fn remove(&mut self, id: &str) {
        let inside: Vec<String> = (self.nodes.iter())
            .filter(|(_, n)| n.place.parent.as_deref() == Some(id))
            .map(|(id, _)| id.clone())
            .collect();
        for id in inside {
            self.remove(&id);
        }
        let node = self.nodes.remove(id).unwrap();
        let content = self.hidden.remove(id).unwrap_or(node.content);
        self.trashed.push((id.into(), text(&content)));
    }
    fn spoil(&mut self, id: &str) {
        let node = self.nodes.get_mut(id).unwrap();
        node.broken = true;
        self.hidden
            .insert(id.into(), std::mem::take(&mut node.content));
    }
    fn repair(&mut self, id: &str) -> bool {
        let Some(node) = self.nodes.get_mut(id) else {
            return false;
        };
        // Bản hỏng đã bị cất đi rồi bản trên server quay lại.
        let Some(content) = self.hidden.remove(id) else {
            return false;
        };
        node.broken = false;
        node.kind = kind_of(&content).to_owned();
        node.content = content;
        true
    }
    fn set_fuse(&mut self, writes: Option<usize>) {
        self.fuse.left = writes;
    }
    fn revive(&mut self) {
        self.fuse = Fuse::default();
    }
    fn discarded(&self, id: &str) -> bool {
        self.trashed.iter().any(|(at, _)| at == id)
    }
    fn aside(&self) -> String {
        self.aside
            .iter()
            .map(|(_, content)| text(content) + "\n")
            .collect()
    }
    fn take_aside(&mut self) -> Option<Content> {
        let at = self.aside.iter().position(|(_, c)| c.contains_key("url"))?;
        Some(self.aside.remove(at).1)
    }
}

/// Nội dung đúng như app ghi xuống file.
pub fn canonical(value: serde_json::Value) -> Content {
    content_of(&serde_json::from_value(value).unwrap()).unwrap()
}
