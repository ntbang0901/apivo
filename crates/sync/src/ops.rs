//! Changes on this machine that the server does not know yet.

use std::collections::HashSet;

use apivo_store::Content;
use apivo_wire::Op;

use crate::{
    Node, Snapshot,
    plan::top_down,
    state::{Disk, State},
};

/// [`operations`] without those that would take something from everyone because this machine cannot
/// see it: a broken file of an unknown item, or a symlink the app does not follow. What waits for
/// the user stays here too, with anything new inside it.
pub fn sendable(state: &State, local: &Snapshot, disk: &impl Disk) -> Vec<Op> {
    let mut ops = operations_but(state, local, &|node, shared| disk.waits(node, shared));
    let unsure = disk.unsure();
    ops.retain(|op| {
        let base = state.base.get(&op.id).filter(|base| !base.deleted);
        let is_hidden = base.is_some_and(|base| disk.is_behind_link(&op.id, &base.content));
        !(is_hidden || op.delete && unsure)
    });
    ops
}

/// Creates and updates go from the top down; deletes go from the bottom up, and last.
pub fn operations(state: &State, local: &Snapshot) -> Vec<Op> {
    operations_but(state, local, &|_, _| false)
}

fn operations_but(
    state: &State,
    local: &Snapshot,
    waits: &dyn Fn(&Node, Option<&Content>) -> bool,
) -> Vec<Op> {
    let mut ops = vec![];
    let mut absent: HashSet<String> = HashSet::new();
    for id in top_down(local) {
        let node = &local[&id];
        let known = state.base.get(&id);
        let base = known.filter(|base| !base.deleted);
        let parent = node.place.parent.as_ref();
        let homeless = parent.is_some_and(|parent| absent.contains(parent));
        let denied = state.refused.get(&id).is_some_and(|refused| {
            refused.content == node.content
                && (base.is_some() || refused.parent == node.place.parent)
        });
        let shared = base.map(|base| &base.content);
        let is_new_text = shared != Some(&node.content);
        // While some change has not been merged, do not send anything over it.
        if node.broken
            || homeless
            || state.held.contains_key(&id)
            || (denied && base.is_none())
            || (is_new_text && waits(node, shared))
        {
            if base.is_none() {
                absent.insert(id);
            }
            continue;
        }
        let content = base
            .is_none_or(|base| base.content != node.content && !denied)
            .then(|| node.content.clone());
        let place = base
            .is_none_or(|base| base.place != node.place)
            .then(|| node.place.clone());
        if content.is_some() || place.is_some() {
            ops.push(Op {
                kind: node.kind.clone(),
                base_content: known.map(|base| base.content_rev),
                base_place: known.map(|base| base.place_rev),
                content,
                place,
                delete: false,
                id,
            });
        }
    }
    let old: Snapshot = (state.base.iter())
        .filter(|(_, base)| !base.deleted)
        .map(|(id, base)| {
            let node = Node {
                kind: base.kind.clone(),
                place: base.place.clone(),
                content: Content::new(),
                broken: false,
            };
            (id.clone(), node)
        })
        .collect();
    for id in top_down(&old).into_iter().rev() {
        if local.contains_key(&id) {
            continue;
        }
        let base = &state.base[&id];
        ops.push(Op {
            kind: base.kind.clone(),
            base_content: Some(base.content_rev),
            base_place: Some(base.place_rev),
            content: None,
            place: None,
            delete: true,
            id,
        });
    }
    ops
}
