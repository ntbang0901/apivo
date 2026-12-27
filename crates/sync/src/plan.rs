//! Bản nền, bản ở máy và tin từ server cho ra bản phải có ở máy và bản nền mới. Toàn hàm thuần.

use std::collections::{BTreeMap, HashSet};

use s1post_store::{Content, Kind, MONITOR_KIND, merge_content};
use s1post_wire::{News, Question, Remote, digest};

use crate::{
    Node, Notes, Snapshot,
    beside::{FILE, misfit_file},
    rules::broken,
    state::{Base, Held, MANIFEST, Reason, Refusal, State},
};

pub struct Plan {
    pub target: Snapshot,
    pub base: BTreeMap<String, Base>,
    pub held: BTreeMap<String, Held>,
    pub questions: Vec<Question>,
    /// Phần tử rời workspace vì không còn thấy được, không phải vì ai đã xóa.
    pub aside: HashSet<String>,
    pub notes: Notes,
}

fn node_of(base: &Base) -> Node {
    Node {
        kind: base.kind.clone(),
        place: base.place.clone(),
        content: base.content.clone(),
        broken: false,
    }
}

fn kind_in(content: &Content) -> String {
    let kind = content.get("kind").and_then(serde_json::Value::as_str);
    kind.unwrap_or_default().to_owned()
}

/// Chạy lại với cùng tin sau khi đã ghi được một phần thì vẫn ra cùng kết quả.
pub fn reconcile(state: &State, local: &Snapshot, news: &BTreeMap<String, News>) -> Plan {
    let mut plan = Plan {
        target: local.clone(),
        base: state.base.clone(),
        held: BTreeMap::new(),
        questions: vec![],
        aside: HashSet::new(),
        notes: Notes::default(),
    };
    for (id, news) in news {
        match &news.item {
            Some(remote) => receive(&mut plan, state, local, id, remote),
            // Coi "không còn thấy" như "đã bị xóa".
            None if broken("an-la-xoa") => {
                if let Some(base) = plan.base.get_mut(id) {
                    base.deleted = true;
                }
                plan.target.remove(id);
            }
            // Tên workspace luôn còn ở máy, kể cả khi không được thấy bản của server.
            None if id == MANIFEST => drop(plan.base.remove(id)),
            None => {
                plan.base.remove(id);
                plan.target.remove(id);
                plan.aside.insert(id.clone());
            }
        }
    }
    let is_sent = |id: &String| news.get(id).is_some_and(|news| news.item.is_some());
    for id in state.taken.iter().filter(|id| !is_sent(id)) {
        plan.target.remove(id);
        plan.aside.insert(id.clone());
    }
    for id in &state.undo {
        let Some(base) = plan.base.get(id).filter(|base| !base.deleted) else {
            continue;
        };
        plan.notes.undone += 1;
        let base = node_of(base);
        match plan.target.get_mut(id) {
            Some(node) => node.place = base.place,
            None => drop(plan.target.insert(id.clone(), base)),
        }
    }
    let gone = std::mem::take(&mut plan.aside);
    set_aside(&mut plan, gone);
    mend(&mut plan, local);
    refuse_misfits(&mut plan, state, local, news);
    plan
}

/// Thứ ở máy đang nằm trong folder không còn thấy được: có chỗ cũ trên server thì về chỗ cũ, chưa
/// từng lên server thì cất đi cùng folder.
fn set_aside(plan: &mut Plan, mut gone: HashSet<String>) {
    loop {
        let inside: Vec<String> = (plan.target.iter())
            .filter(|(_, node)| {
                let parent = node.place.parent.as_ref();
                parent.is_some_and(|up| gone.contains(up) && !plan.target.contains_key(up))
            })
            .map(|(id, _)| id.clone())
            .collect();
        if inside.is_empty() {
            break;
        }
        for id in inside {
            let old = plan.base.get(&id).filter(|base| !base.deleted);
            let old = old.map(|base| base.place.clone());
            let Some(node) = plan.target.get_mut(&id) else {
                continue;
            };
            match old.filter(|old| old.parent != node.place.parent) {
                Some(old) => {
                    node.place = old;
                    plan.notes.place_lost += 1;
                }
                None => {
                    plan.target.remove(&id);
                    gone.insert(id);
                }
            }
        }
    }
    plan.notes.put_aside += gone.len();
    plan.aside = gone;
}

fn receive(plan: &mut Plan, state: &State, local: &Snapshot, id: &String, remote: &Remote) {
    let known = state.base.get(id);
    let base = known.filter(|base| !base.deleted);
    let here = local.get(id);
    if known.is_some_and(|base| {
        base.content_rev == remote.content_rev && base.place_rev == remote.place_rev
    }) {
        return;
    }
    let theirs = Node {
        kind: remote.kind.clone(),
        place: remote.place.clone(),
        content: remote.content.clone(),
        broken: false,
    };
    let hold = |plan: &mut Plan| {
        let held = Held {
            reason: Reason::Broken,
            remote: remote.clone(),
        };
        plan.held.insert(id.clone(), held);
    };
    if remote.deleted {
        match here {
            Some(here) if here.broken => return hold(plan),
            Some(here) if base.is_some_and(|base| base.content == here.content) => {
                plan.target.remove(id);
            }
            Some(_) => plan.notes.revived += 1,
            None => {}
        }
        plan.base.insert(id.clone(), remote.into());
        return;
    }
    let Some(here) = here else {
        match base {
            // Ở đây đã xóa, bên kia lại vừa sửa nội dung: giữ chữ, đưa về lại. So bằng số chứ không
            // so chữ: người ta có thể vừa chọn lại đúng bản cũ khi trả lời câu hỏi, đó vẫn là một
            // lần sửa.
            Some(base)
                if (base.content_rev != remote.content_rev && !broken("xoa-chu"))
                    || base.content != remote.content =>
            {
                plan.notes.revived += 1;
                plan.target.insert(id.clone(), theirs);
            }
            Some(_) => {}
            None => {
                plan.target.insert(id.clone(), theirs);
            }
        }
        plan.base.insert(id.clone(), remote.into());
        return;
    };
    let mut node = here.clone();
    if base.is_none_or(|base| base.place_rev != remote.place_rev) {
        let moved_here = base.is_none_or(|base| base.place.parent != here.place.parent);
        if moved_here && here.place.parent != remote.place.parent {
            plan.notes.place_lost += 1;
        }
        node.place = remote.place.clone();
    }
    if here.broken {
        let mut half = Base::from(remote);
        if base.is_none_or(|base| base.content_rev != remote.content_rev) {
            hold(plan);
            match base {
                Some(base) => {
                    half.kind.clone_from(&base.kind);
                    half.content.clone_from(&base.content);
                    half.content_rev = base.content_rev;
                }
                None => return,
            }
        }
        plan.base.insert(id.clone(), half);
        plan.target.insert(id.clone(), node);
        return;
    }
    if base.is_none_or(|base| base.content_rev != remote.content_rev)
        && here.content != remote.content
    {
        if base.is_some_and(|base| base.content == here.content) {
            node.content.clone_from(&remote.content);
        } else if base.is_none_or(|base| base.content != remote.content) {
            let common = base.map(|base| &base.content);
            let (merged, fields) = merge_content(common, &here.content, &remote.content);
            if fields.is_empty() {
                plan.notes.merged_quietly += 1;
            } else {
                plan.notes.questions += 1;
                let asked = question(id, fields, &here.content, &remote.content);
                plan.questions.push(asked);
            }
            node.content = merged;
        }
        node.kind = kind_in(&node.content);
    }
    plan.base.insert(id.clone(), remote.into());
    plan.target.insert(id.clone(), node);
}

/// Phần tử server đã có mà bị chuyển vào chỗ server không cho tạo. Đó cũng là một lần chuyển không
/// được phép, phải về chỗ cũ: nằm lại đó thì sửa gì trong nó cũng không tới được ai.
pub(crate) fn stranded(state: &State, local: &Snapshot) -> Vec<String> {
    let shared = |id: &String| state.base.get(id).is_some_and(|base| !base.deleted);
    let denied = |id: &String| {
        let refused = state.refused.get(id);
        refused.is_some_and(|refused| {
            refused.why == Refusal::Denied
                && local
                    .get(id)
                    .is_some_and(|node| node.content == refused.content)
        })
    };
    let under_denied = |parent: &String| {
        let mut up = Some(parent);
        let mut seen = HashSet::new();
        while let Some(id) = up.filter(|id| seen.insert(*id)) {
            if !shared(id) && denied(id) {
                return true;
            }
            up = local.get(id).and_then(|node| node.place.parent.as_ref());
        }
        false
    };
    let moved_out = |node: &Node| {
        let parent = node.place.parent.as_ref();
        parent.is_some_and(|up| !shared(up) && under_denied(up))
    };
    (local.iter())
        .filter(|(id, node)| shared(id) && moved_out(node))
        .map(|(id, _)| id.clone())
        .collect()
}

/// Cùng một chỗ đụng thì cùng một mã, nên ghép lại sau khi tắt giữa chừng không hỏi hai lần.
fn question(id: &str, fields: Vec<String>, mine: &Content, theirs: &Content) -> Question {
    let mut key = format!("{id}\0").into_bytes();
    key.extend(digest(mine));
    key.extend(digest(theirs));
    Question {
        id: uuid::Uuid::new_v5(&uuid::Uuid::NAMESPACE_OID, &key).to_string(),
        item: id.into(),
        fields,
        mine: mine.clone(),
        theirs: theirs.clone(),
        seq: 0,
        settled: false,
        on: 0,
    }
}

/// Ghép từng phần tử xong thì cây có thể thiếu folder cha hoặc có vòng. Sửa ở đây.
fn mend(plan: &mut Plan, local: &Snapshot) {
    loop {
        let missing: Vec<String> = (plan.target.values())
            .filter_map(|node| node.place.parent.clone())
            .filter(|parent| !plan.target.contains_key(parent))
            .collect();
        let mut lost = HashSet::new();
        for id in &missing {
            if plan.target.contains_key(id) || lost.contains(id) {
                continue;
            }
            let node = local.get(id).cloned();
            match node.or_else(|| plan.base.get(id).map(node_of)) {
                Some(node) => {
                    plan.notes.revived += 1;
                    plan.aside.remove(id);
                    plan.target.insert(id.clone(), node);
                }
                None => {
                    lost.insert(id.clone());
                }
            }
        }
        // Cha chưa từng tới máy này thì phần tử chưa có chỗ đặt.
        if !lost.is_empty() {
            plan.target.retain(|_, node| {
                node.place
                    .parent
                    .as_ref()
                    .is_none_or(|up| !lost.contains(up))
            });
        }
        if break_one_loop(plan) || !missing.is_empty() {
            continue;
        }
        return;
    }
}

fn break_one_loop(plan: &mut Plan) -> bool {
    for id in plan.target.keys().cloned().collect::<Vec<_>>() {
        let mut seen = HashSet::new();
        let mut up = Some(id);
        while let Some(at) = up.take() {
            if !seen.insert(at.clone()) {
                // Cây của server không có vòng, nên chỉ cần bỏ các lần chuyển ở máy nằm trong vòng.
                let mut turned = false;
                for at in &seen {
                    let old = plan.base.get(at).filter(|base| !base.deleted);
                    let old = old.map(|base| base.place.clone());
                    let Some(node) = plan.target.get_mut(at) else {
                        continue;
                    };
                    if let Some(old) = old.filter(|old| old.parent != node.place.parent) {
                        node.place = old;
                        plan.notes.place_lost += 1;
                        turned = true;
                    }
                }
                if !turned {
                    plan.target.retain(|id, _| !seen.contains(id));
                }
                return true;
            }
            up = plan
                .target
                .get(&at)
                .and_then(|node| node.place.parent.clone());
        }
    }
    false
}

/// Loại lạ, hoặc chỗ mà workspace không đặt được: để chờ, không ghi.
fn misfit(id: &str, node: &Node, target: &Snapshot) -> Option<Reason> {
    let parent = node.place.parent.as_ref();
    let parent = parent
        .and_then(|id| target.get(id))
        .map(|up| up.kind.as_str());
    let top = node.place.parent.is_none();
    let inside_group = matches!(parent, Some("collection" | "folder"));
    let fits = match node.kind.as_str() {
        "workspace" | MONITOR_KIND => top,
        FILE if top => return misfit_file(id, node),
        FILE => false,
        other => match serde_json::from_value::<Kind>(other.into()) {
            Err(_) => return Some(Reason::Newer),
            Ok(Kind::Mock) => top && s1post_store::carries_only_its_files(&node.content),
            Ok(Kind::Collection | Kind::Environment | Kind::Dataset) => top,
            Ok(Kind::Folder | Kind::Request | Kind::WebSocket | Kind::Grpc) => inside_group,
        },
    };
    (!fits).then_some(Reason::NotTaken)
}

fn refuse_misfits(plan: &mut Plan, state: &State, local: &Snapshot, news: &BTreeMap<String, News>) {
    loop {
        let wrong: Vec<(String, Reason, Remote)> = (news.values())
            .filter_map(|news| {
                let remote = news.item.as_ref().filter(|remote| !remote.deleted)?;
                // Mỗi phần tử chỉ để chờ một lần: bản ở máy được trả về có khi cũng không đặt được,
                // xét lại nó thì vòng này không bao giờ dừng.
                if plan.held.contains_key(&news.id) {
                    return None;
                }
                let node = plan.target.get(&news.id)?;
                let reason = misfit(&news.id, node, &plan.target)?;
                Some((news.id.clone(), reason, remote.clone()))
            })
            .collect();
        if wrong.is_empty() {
            return;
        }
        for (id, reason, remote) in wrong {
            match local.get(&id) {
                Some(node) => drop(plan.target.insert(id.clone(), node.clone())),
                None => drop(plan.target.remove(&id)),
            }
            match state.base.get(&id) {
                Some(base) => drop(plan.base.insert(id.clone(), base.clone())),
                None => drop(plan.base.remove(&id)),
            }
            plan.held.insert(id, Held { reason, remote });
        }
        // Con của thứ vừa giữ lại cũng chưa có chỗ đặt.
        let orphans: Vec<String> = (plan.target.iter())
            .filter(|(_, node)| {
                let parent = node.place.parent.as_ref();
                parent.is_some_and(|up| !plan.target.contains_key(up))
            })
            .map(|(id, _)| id.clone())
            .collect();
        for id in orphans {
            plan.target.remove(&id);
            if let Some(remote) = news.get(&id).and_then(|news| news.item.clone()) {
                plan.base.remove(&id);
                let reason = Reason::NotTaken;
                plan.held.insert(id, Held { reason, remote });
            }
        }
    }
}

/// Cha đứng trước con. Phần tử không tới được từ gốc thì không có trong danh sách.
pub fn top_down(tree: &Snapshot) -> Vec<String> {
    let mut children: BTreeMap<Option<&String>, Vec<&String>> = BTreeMap::new();
    for (id, node) in tree {
        children
            .entry(node.place.parent.as_ref())
            .or_default()
            .push(id);
    }
    let mut line: Vec<&String> = children.get(&None).cloned().unwrap_or_default();
    let mut at = 0;
    while at < line.len() {
        line.extend(children.get(&Some(line[at])).into_iter().flatten());
        at += 1;
    }
    line.into_iter().cloned().collect()
}
