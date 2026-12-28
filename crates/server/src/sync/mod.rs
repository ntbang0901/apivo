//! Push, pull, old versions, workspaces. Every function asks for a `Pass` and takes the workspace
//! ID from it.

pub mod ask;
pub mod at;
mod attach;
pub mod pull;
pub mod push;
mod routes;
pub mod versions;
pub mod workspaces;

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension, params};
use s1post_access::{Access, Caller, On, Pass, need};
use s1post_wire::{Content, Place, Remote, Row};

use crate::{data::Blobs, door::error::Trouble};

pub fn endpoints() -> Vec<crate::door::Endpoint> {
    [routes::endpoints(), attach::endpoints()]
        .into_iter()
        .flatten()
        .collect()
}

/// Workspace ID and team of a call that got through the door.
pub fn space<N: s1post_access::Need>(pass: &Pass<N>) -> Result<(&str, &str), Trouble> {
    match (&pass.path.workspace, &pass.path.team) {
        (Some(workspace), Some(team)) => Ok((&workspace.id, team)),
        _ => Err(Trouble::not_found()),
    }
}

/// The current row of an item in the store.
#[derive(Clone)]
pub(crate) struct Stored {
    pub row: Row,
    pub blob: String,
}

pub(crate) fn stored(
    db: &Connection,
    workspace: &str,
    id: &str,
) -> Result<Option<Stored>, Trouble> {
    let mut query = db.prepare_cached(
        "SELECT kind, root, parent, position, content_rev, place_rev, deleted, blob
         FROM item WHERE workspace = ?1 AND id = ?2",
    )?;
    let found = query
        .query_row([workspace, id], |r| {
            Ok(Stored {
                row: Row {
                    kind: r.get(0)?,
                    root: r.get(1)?,
                    place: Place {
                        parent: r.get(2)?,
                        order: r.get(3)?,
                    },
                    content_rev: r.get(4)?,
                    place_rev: r.get(5)?,
                    deleted: r.get(6)?,
                },
                blob: r.get(7)?,
            })
        })
        .optional()?;
    Ok(found)
}

/// Read rights by outermost item, asked once per root within a call.
pub(crate) struct Readable<'a> {
    access: Access<'a>,
    who: &'a Caller,
    workspace: &'a str,
    known: HashMap<String, bool>,
}

impl<'a> Readable<'a> {
    pub fn new(db: &'a Connection, now: i64, who: &'a Caller, workspace: &'a str) -> Self {
        Self {
            access: Access { db, now },
            who,
            workspace,
            known: HashMap::new(),
        }
    }

    pub fn root(&mut self, root: &str) -> Result<bool, Trouble> {
        if let Some(&known) = self.known.get(root) {
            return Ok(known);
        }
        let on = On::Item(self.workspace, root);
        let can = match self.access.check::<need::Read>(self.who, on) {
            Ok(_) => true,
            Err(s1post_access::Denied::Broken(error)) => return Err(Trouble::Internal(error)),
            Err(_) => false,
        };
        self.known.insert(root.into(), can);
        Ok(can)
    }
}

/// Editor names, as the viewer is allowed to know them.
pub(crate) struct Names {
    known: HashMap<String, String>,
    /// In a partner workspace, only these people's names are shown.
    visible: Option<std::collections::HashSet<String>>,
}

impl Names {
    pub fn new(db: &Connection, now: i64, who: &Caller, pass: &Pass<need::See>) -> Self {
        let partner = pass.path.workspace.as_ref().filter(|s| s.kind == "partner");
        let visible = partner.map(|space| {
            let access = Access { db, now };
            access.people(who, &space.id).unwrap_or_default()
        });
        Self {
            known: HashMap::new(),
            visible,
        }
    }

    pub fn of(&mut self, db: &Connection, account: &str) -> Result<String, Trouble> {
        if self.visible.as_ref().is_some_and(|v| !v.contains(account)) {
            return Ok(String::new());
        }
        if let Some(name) = self.known.get(account) {
            return Ok(name.clone());
        }
        let name: Option<String> = db
            .prepare_cached("SELECT name FROM account WHERE id = ?1")?
            .query_row(params![account], |r| r.get(0))
            .optional()?;
        let name = name.unwrap_or_default();
        self.known.insert(account.into(), name.clone());
        Ok(name)
    }
}

pub(crate) fn content(
    db: &Connection,
    blobs: &Blobs,
    hash: &str,
) -> Result<(Content, usize), Trouble> {
    let bytes = blobs
        .get(db, hash)?
        .ok_or_else(|| Trouble::Internal(format!("content {hash} is missing")))?;
    Ok((serde_json::from_slice(&bytes)?, bytes.len()))
}

/// Columns that read out as `Remote`, in the order [`remote`] expects.
pub(crate) const REMOTE: &str =
    "kind, root, parent, position, content_rev, place_rev, deleted, seq, changed_by, blob";

/// One row of `item` or `item_version`, content not read yet.
pub(crate) struct Line {
    pub id: String,
    pub stored: Stored,
    pub seq: i64,
    pub by: String,
}

/// `row` has the ID in the first column, then [`REMOTE`].
pub(crate) fn line(r: &rusqlite::Row) -> rusqlite::Result<Line> {
    Ok(Line {
        id: r.get(0)?,
        stored: Stored {
            row: Row {
                kind: r.get(1)?,
                root: r.get(2)?,
                place: Place {
                    parent: r.get(3)?,
                    order: r.get(4)?,
                },
                content_rev: r.get(5)?,
                place_rev: r.get(6)?,
                deleted: r.get(7)?,
            },
            blob: r.get(10)?,
        },
        seq: r.get(8)?,
        by: r.get(9)?,
    })
}

/// Joins content and name into a row. Also returns the number of content bytes.
pub(crate) fn remote(
    db: &Connection,
    blobs: &Blobs,
    names: &mut Names,
    line: Line,
) -> Result<(Remote, usize), Trouble> {
    let (content, size) = content(db, blobs, &line.stored.blob)?;
    let row = line.stored.row;
    let remote = Remote {
        id: line.id,
        kind: row.kind,
        root: row.root,
        place: row.place,
        content,
        content_rev: row.content_rev,
        place_rev: row.place_rev,
        deleted: row.deleted,
        seq: line.seq,
        by: names.of(db, &line.by)?,
    };
    Ok((remote, size))
}

#[cfg(test)]
mod tests;
