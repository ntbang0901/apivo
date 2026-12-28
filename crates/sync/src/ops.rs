//! Changes on this machine that the server does not know yet.

use std::collections::HashSet;

use s1post_wire::Op;

use crate::{Node, Snapshot, plan::top_down, state::State};

/// Creates and updates go from the top down; deletes go from the bottom up, and last.
pub fn operations(state: &State, local: &Snapshot) -> Vec<Op> {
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
        // While some change has not been merged, do not send anything over it.
        if node.broken || homeless || state.held.contains_key(&id) || (denied && base.is_none()) {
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
                content: s1post_store::Content::new(),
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
