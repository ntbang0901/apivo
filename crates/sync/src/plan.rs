//! Base, local copy and news from the server give what should be on this machine and the new base.
//! Pure functions only.

use std::collections::{BTreeMap, HashSet};

use s1post_store::{Content, Kind, MONITOR_KIND, merge_content};
use s1post_wire::{News, Question, Remote, digest};

use crate::{
    Node, Notes, Snapshot,
    beside::{FILE, file_folders, is_file_and_folder, misfit_file},
    files::is_manifest,
    rules::broken,
    state::{Base, GLOBALS, Held, MANIFEST, Reason, Refusal, State, WORKSPACE},
};

pub struct Plan {
    pub target: Snapshot,
    pub base: BTreeMap<String, Base>,
    pub held: BTreeMap<String, Held>,
    pub questions: Vec<Question>,
    /// The item leaves the workspace because it can no longer be seen, not because anyone deleted
    /// it.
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

/// Running again with the same news after part of it was written still gives the same result.
/// `blocked` are the items this machine has no room for right now.
pub fn reconcile(
    state: &State,
    local: &Snapshot,
    news: &BTreeMap<String, News>,
    blocked: &HashSet<String>,
) -> Plan {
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
            // Treat "no longer visible" like "deleted".
            None if broken("hidden-is-deleted") => {
                if let Some(base) = plan.base.get_mut(id) {
                    base.deleted = true;
                }
                plan.target.remove(id);
            }
            // The workspace name always stays on this machine, even when the server's copy may not
            // be seen.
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
    refuse_misfits(&mut plan, state, local, news, blocked);
    plan
}

/// Something local sitting in a folder that can no longer be seen: if it has an old place on the
/// server it goes back there; if it never reached the server it is put away with the folder.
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
            // Deleted here while the other side just edited the content: keep the text and bring it
            // back. Compare numbers, not text: they may have chosen the old version again when
            // answering a question, and that is still an edit.
            Some(base)
                if (base.content_rev != remote.content_rev && !broken("delete-loses-text"))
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

/// An item the server has was moved to where the server does not allow creating. That is also a
/// move that is not allowed, so it must go back: left there, edits inside it would reach nobody.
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

/// The same clash gets the same ID, so merging again after a stop halfway does not ask twice.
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

/// Merging item by item can leave a tree with a missing parent folder or a loop. Fix that here.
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
        // The parent never reached this machine, so the item has nowhere to go yet.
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
                // The server's tree has no loops, so dropping the local moves in the loop is
                // enough.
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

/// The fixed IDs hold one kind each, and an item on disk only turns into another kind of request.
fn is_kind_allowed(id: &str, kind: &str, here: Option<&Node>) -> bool {
    let is_item = |kind: &str| serde_json::from_value::<Kind>(kind.into()).is_ok_and(Kind::is_item);
    let is_named = match id {
        MANIFEST => kind == WORKSPACE,
        GLOBALS => kind == "environment",
        _ => kind != WORKSPACE,
    };
    is_named && here.is_none_or(|here| here.kind == kind || (is_item(&here.kind) && is_item(kind)))
}

/// An unknown kind, or a place the workspace cannot hold it: keep waiting, do not write.
fn misfit(id: &str, node: &Node, here: Option<&Node>, target: &Snapshot) -> Option<Reason> {
    let parent = node.place.parent.as_ref();
    let parent = parent
        .and_then(|id| target.get(id))
        .map(|up| up.kind.as_str());
    let top = node.place.parent.is_none();
    let inside_group = matches!(parent, Some("collection" | "folder"));
    let fits = match node.kind.as_str() {
        WORKSPACE => top && is_manifest(&node.content),
        MONITOR_KIND => top,
        FILE if top => return misfit_file(id, node),
        FILE => false,
        other => match serde_json::from_value::<Kind>(other.into()) {
            Err(_) => return Some(Reason::Newer),
            Ok(Kind::Mock) => top && s1post_store::carries_only_its_files(&node.content),
            Ok(Kind::Collection | Kind::Environment | Kind::Dataset) => top,
            Ok(Kind::Folder | Kind::Request | Kind::WebSocket | Kind::Grpc) => inside_group,
        },
    };
    (!fits || !is_kind_allowed(id, &node.kind, here)).then_some(Reason::NotTaken)
}

fn refuse_misfits(
    plan: &mut Plan,
    state: &State,
    local: &Snapshot,
    news: &BTreeMap<String, News>,
    blocked: &HashSet<String>,
) {
    // Each item is given back only once: the local copy may not fit either, and checking it again
    // would loop forever.
    let mut kept: HashSet<String> = HashSet::new();
    loop {
        let folders = file_folders(&plan.target);
        let wrong: Vec<(String, Reason, Remote)> = (news.values())
            .filter_map(|news| {
                let remote = news.item.as_ref().filter(|remote| !remote.deleted)?;
                if kept.contains(&news.id) {
                    return None;
                }
                let node = plan.target.get(&news.id)?;
                let clash = node.kind == FILE
                    && (blocked.contains(&news.id)
                        || is_file_and_folder(&news.id, node, &plan.target, &folders));
                let reason = misfit(&news.id, node, local.get(&news.id), &plan.target)
                    .or(clash.then_some(Reason::NotTaken))?;
                Some((news.id.clone(), reason, remote.clone()))
            })
            .collect();
        if wrong.is_empty() {
            return;
        }
        for (id, reason, remote) in wrong {
            give_back(plan, state, local, &id, Held { reason, remote });
            kept.insert(id);
        }
        rehome(plan, state, local, news, &mut kept);
    }
}

/// The item stays as it was before this pull, and its news waits.
fn give_back(plan: &mut Plan, state: &State, local: &Snapshot, id: &str, held: Held) {
    match local.get(id) {
        Some(node) => drop(plan.target.insert(id.to_owned(), node.clone())),
        None => drop(plan.target.remove(id)),
    }
    match state.base.get(id) {
        Some(base) => drop(plan.base.insert(id.to_owned(), base.clone())),
        None => drop(plan.base.remove(id)),
    }
    plan.held.entry(id.to_owned()).or_insert(held);
}

/// Items whose parent was just held back stay where they are on this machine, with the folders
/// they are in. What has no place here either way waits, together with everything inside: anything
/// missing here without waiting would be read as deleted by the user.
fn rehome(
    plan: &mut Plan,
    state: &State,
    local: &Snapshot,
    news: &BTreeMap<String, News>,
    kept: &mut HashSet<String>,
) {
    loop {
        let reached: HashSet<String> = top_down(&plan.target).into_iter().collect();
        let lost: Vec<String> = (plan.target.keys())
            .filter(|id| !reached.contains(*id))
            .cloned()
            .collect();
        if lost.is_empty() {
            return;
        }
        let known = |id: &String| news.get(id).and_then(|news| news.item.clone());
        let returns = |id: &String| {
            let is_new = !kept.contains(id) && local.contains_key(id);
            known(id).filter(|_| is_new).map(|item| (id.clone(), item))
        };
        let mut back: Vec<(String, Remote)> = (lost.iter())
            .filter_map(|id| {
                let parent = plan.target[id].place.parent.as_ref()?;
                let is_missing = !plan.target.contains_key(parent);
                is_missing.then(|| returns(parent).or_else(|| returns(id)))?
            })
            .collect();
        if back.is_empty() {
            back = lost.iter().filter_map(returns).collect();
        }
        for (id, remote) in &back {
            let (reason, remote) = (Reason::NotTaken, remote.clone());
            give_back(plan, state, local, id, Held { reason, remote });
            kept.insert(id.clone());
        }
        if !back.is_empty() {
            continue;
        }
        for id in lost {
            plan.target.remove(&id);
            if local.contains_key(&id) {
                plan.notes.put_aside += 1;
                plan.aside.insert(id.clone());
            }
            let base = plan.base.remove(&id).filter(|base| !base.deleted);
            let remote = known(&id).or_else(|| base.map(|base| remote_of(&id, base)));
            if let Some(remote) = remote {
                let reason = Reason::NotTaken;
                plan.held.entry(id).or_insert(Held { reason, remote });
            }
        }
    }
}

/// The base as the server would tell it.
fn remote_of(id: &str, base: Base) -> Remote {
    Remote {
        id: id.to_owned(),
        root: String::new(),
        seq: base.content_rev.max(base.place_rev),
        by: String::new(),
        kind: base.kind,
        place: base.place,
        content: base.content,
        content_rev: base.content_rev,
        place_rev: base.place_rev,
        deleted: base.deleted,
    }
}

/// Parents come before children. Items unreachable from the root are not listed.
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
