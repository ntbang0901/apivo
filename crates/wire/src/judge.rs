use crate::{Op, Outcome, Place};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Want {
    See,
    Edit,
    Create,
    Remove,
}

/// The sender's rights, asked per outermost item.
pub trait Rights {
    /// For `Create`, `root` is the ID about to be created, which amounts to asking about the whole
    /// workspace.
    fn may(&self, root: &str, want: Want) -> bool;
}

#[derive(Clone, Debug)]
pub struct Row {
    pub kind: String,
    pub root: String,
    pub place: Place,
    pub content_rev: i64,
    pub place_rev: i64,
    pub deleted: bool,
}

/// The tree of a workspace as the server currently has it.
pub trait Tree {
    fn row(&self, id: &str) -> Option<Row>;
    fn has_children(&self, id: &str) -> bool;
}

#[derive(Debug, PartialEq)]
pub enum Verdict {
    /// This was already done earlier.
    Already(Outcome),
    /// It can be written, with `root` being the outermost item after the write.
    Write { root: String },
}

/// Whether a change can go in. The kind of an outermost item decides which role table applies, so
/// it cannot change after creation.
pub fn judge(tree: &impl Tree, rights: &impl Rights, op: &Op) -> Result<Verdict, Outcome> {
    let now = tree.row(&op.id);
    if let Some(now) = &now {
        if !rights.may(&now.root, Want::See) {
            return Err(Outcome::Taken);
        }
        let want = if op.delete { Want::Remove } else { Want::Edit };
        if !rights.may(&now.root, want) {
            return Err(Outcome::Denied);
        }
        if op.delete && now.deleted {
            return Ok(Verdict::Already(Outcome::Done {
                content_rev: now.content_rev,
                place_rev: now.place_rev,
            }));
        }
        // Each part touched must still be the version the client saw. Deleting and restoring touch
        // both.
        let content = op.content.is_some() || op.delete || now.deleted;
        let place = op.place.is_some() || op.delete || now.deleted;
        if (content && op.base_content != Some(now.content_rev))
            || (place && op.base_place != Some(now.place_rev))
        {
            return Err(Outcome::Stale);
        }
        let top = now.root == op.id;
        if top && op.content.is_some() && op.kind != now.kind {
            return Err(Outcome::Invalid);
        }
    } else if op.content.is_none() || op.place.is_none() {
        // A pack carrying both content and position can recreate something deleted so long ago that
        // the server forgot it.
        return Err(Outcome::Stale);
    }
    if op.delete && tree.has_children(&op.id) {
        return Err(Outcome::HasChildren);
    }
    let mut root = now
        .as_ref()
        .map_or_else(|| op.id.clone(), |now| now.root.clone());
    // Restoring without giving a position goes back to the old one: the parent may have been
    // deleted, or moved somewhere this person cannot edit.
    let back = now
        .as_ref()
        .filter(|now| now.deleted && !op.delete)
        .map(|now| &now.place);
    if let Some(place) = op.place.as_ref().or(back) {
        root = op.id.clone();
        let mut up = place.parent.clone();
        // A tree that already has a loop must not hang this.
        let mut seen = std::collections::HashSet::new();
        while let Some(id) = up {
            if id == op.id || !seen.insert(id.clone()) {
                return Err(Outcome::Cycle);
            }
            match tree.row(&id) {
                Some(row) if !row.deleted && rights.may(&row.root, Want::See) => {
                    root = id;
                    up = row.place.parent;
                }
                _ => return Err(Outcome::ParentGone),
            }
        }
        let want = if root == op.id {
            Want::Create
        } else {
            Want::Edit
        };
        if !rights.may(&root, want) {
            return Err(Outcome::Denied);
        }
    }
    Ok(Verdict::Write { root })
}

#[cfg(test)]
mod tests;
