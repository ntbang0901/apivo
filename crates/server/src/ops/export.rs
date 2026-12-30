//! A workspace as the folder of YAML files the app opens, written straight from a data folder or a
//! backup, so the work is readable even when no server runs.

use std::{collections::BTreeSet, path::Path};

use apivo_store::Workspace;
use apivo_sync::{Node, Snapshot, Tracked, top_down};
use apivo_wire::Place;
use rusqlite::{Connection, OpenFlags, params};

use super::check;
use crate::{
    data::{
        blob::Blobs,
        open::{SERVER_DB, SERVER_STEPS},
    },
    door::error::Trouble,
    sync::content,
};

pub struct Exported {
    pub workspace: String,
    pub items: usize,
    /// What could not be written, as the item and why.
    pub left_out: Vec<(String, String)>,
    /// Attached files the workspace has on the server. The folder does not get them.
    pub attachments: i64,
}

/// Writes the workspace named or numbered `workspace` into `to`, which must be empty or absent.
/// Reads `from`, a backup file, when given, and the data folder `data` otherwise. Blocking.
pub fn export(
    data: &Path,
    from: Option<&Path>,
    workspace: &str,
    to: &Path,
) -> Result<Exported, Trouble> {
    if std::fs::read_dir(to).is_ok_and(|mut entries| entries.next().is_some()) {
        let place = to.display();
        return Err(Trouble::invalid(format!(
            "{place} is not empty; name a new or empty folder"
        )));
    }
    let unpacked = from
        .map(|file| check::unpack(file, &check::room_near(to)))
        .transpose()?;
    let data = unpacked.as_ref().map_or(data, |backup| backup.dir.path());
    let db = open(data)?;
    let (id, name) = find(&db, workspace)?;
    let (snapshot, mut left_out) = read(&db, &Blobs::open(data)?, &id)?;
    let attachments = db.query_row(
        "SELECT count(DISTINCT hash) FROM blob_use WHERE workspace = ?1",
        [&id],
        |r| r.get(0),
    )?;
    let written = write(to, &name, &snapshot, &mut left_out)?;
    Ok(Exported {
        workspace: name,
        items: written,
        left_out,
        attachments,
    })
}

fn open(data: &Path) -> Result<Connection, Trouble> {
    let file = data.join(SERVER_DB);
    if !file.is_file() {
        return Err(Trouble::conflict(
            "there is no server in the data folder yet",
        ));
    }
    let db = Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    db.busy_timeout(std::time::Duration::from_secs(5))?;
    db.pragma_update(None, "query_only", true)?;
    let version: i64 = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if version > SERVER_STEPS.len() as i64 {
        return Err(Trouble::conflict(
            "this data was written by a newer apivo-server; export with that one",
        ));
    }
    Ok(db)
}

/// The ID and name of the workspace with this ID, or else of the only one with this name.
fn find(db: &Connection, wanted: &str) -> Result<(String, String), Trouble> {
    let all: Vec<(String, String, bool)> = db
        .prepare("SELECT id, name, removed_at IS NULL FROM workspace ORDER BY name, id")?
        .query_map(params![], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    // A deleted one is still there to rescue, by its ID only.
    if let Some((id, name, _)) = all.iter().find(|(id, ..)| id == wanted) {
        return Ok((id.clone(), name.clone()));
    }
    let shown = all.iter().filter(|(.., kept)| *kept);
    let named: Vec<_> = shown
        .clone()
        .filter(|(_, name, _)| name == wanted)
        .collect();
    if let [(id, name, _)] = named[..] {
        return Ok((id.clone(), name.clone()));
    }
    let choices: Vec<_> = if named.is_empty() {
        shown.collect()
    } else {
        named
    };
    if choices.is_empty() {
        return Err(Trouble::invalid("this server has no workspace to export"));
    }
    let choices: Vec<String> = choices
        .iter()
        .map(|(id, name, _)| format!("\n  {id}  {name}"))
        .collect();
    Err(Trouble::invalid(format!(
        "name one workspace by its ID; there is no single one called {wanted:?}:{}",
        choices.concat()
    )))
}

type LeftOut = Vec<(String, String)>;

fn read(db: &Connection, blobs: &Blobs, workspace: &str) -> Result<(Snapshot, LeftOut), Trouble> {
    let mut snapshot = Snapshot::new();
    let mut left_out = LeftOut::new();
    let mut query = db.prepare(
        "SELECT id, kind, parent, position, blob FROM item WHERE workspace = ?1 AND deleted = 0",
    )?;
    let mut rows = query.query([workspace])?;
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        let hash: String = row.get(4)?;
        match content(db, blobs, &hash) {
            Ok((content, _)) => {
                let place = Place {
                    parent: row.get(2)?,
                    order: row.get(3)?,
                };
                let node = Node {
                    kind: row.get(1)?,
                    place,
                    content,
                    broken: false,
                };
                snapshot.insert(id, node);
            }
            Err(error) => left_out.push((id, error.to_string())),
        }
    }
    Ok((snapshot, left_out))
}

/// Returns how many items were written.
fn write(
    to: &Path,
    name: &str,
    snapshot: &Snapshot,
    left_out: &mut LeftOut,
) -> Result<usize, Trouble> {
    let mut folder = Workspace::create(to, name).map_err(refused)?;
    let mut tracked = Tracked::default();
    let mut reached = BTreeSet::new();
    let mut written = 0;
    for id in top_down(snapshot) {
        let Some(node) = snapshot.get(&id) else {
            continue;
        };
        match tracked.put(&mut folder, &id, node) {
            Ok(_) => written += 1,
            Err(error) => left_out.push((id.clone(), error.to_string())),
        }
        reached.insert(id);
    }
    for id in snapshot.keys().filter(|id| !reached.contains(*id)) {
        left_out.push((id.clone(), "what it was inside is gone".into()));
    }
    Ok(written)
}

fn refused(error: apivo_store::StoreError) -> Trouble {
    Trouble::invalid(error.to_string())
}
