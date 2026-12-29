//! Creating, updating, deleting and describing workspaces.

use apivo_access::{Access, Act, Caller, Pass, allowed, need};
use apivo_wire::WorkspaceInfo;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::json;

use super::{Readable, space};
use crate::{audit, data::Tx, door::error::Trouble, random};

const LONGEST_NAME: usize = 200;

pub fn name_of(name: &str) -> Result<&str, Trouble> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > LONGEST_NAME {
        return Err(Trouble::invalid_field(
            "name",
            "a name must be 1 to 200 characters",
        ));
    }
    Ok(name)
}

/// The creator becomes the workspace's Admin, or they could not enter what they just created.
pub fn create(
    tx: &Tx,
    team: &str,
    owner: &str,
    credential: Option<&str>,
    id: Option<&str>,
    name: &str,
) -> Result<String, Trouble> {
    let name = name_of(name)?;
    let id = match id {
        Some(id) => {
            let fits = !id.is_empty()
                && id.len() <= 100
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b));
            if !fits {
                return Err(Trouble::invalid_field(
                    "id",
                    "an ID may only hold unaccented letters, digits, dashes and dots",
                ));
            }
            id.to_owned()
        }
        None => random::hex_id::<16>()?,
    };
    let taken = tx
        .db
        .prepare("SELECT 1 FROM workspace WHERE id = ?1")?
        .exists([&id])?;
    if taken {
        return Err(Trouble::conflict("this workspace ID is already taken"));
    }
    tx.db.execute(
        "INSERT INTO workspace (id, team, owner, name, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![id, team, owner, name, tx.now],
    )?;
    tx.db.execute(
        "INSERT INTO role_grant (holder, scope, place, role, owner, at) VALUES (?1, 'workspace', ?2, 'admin', ?1, ?3)",
        params![owner, id, tx.now],
    )?;
    audit::write(
        tx.db,
        tx.now,
        &audit::Entry {
            team: Some(team),
            actor: Some(owner),
            credential,
            act: "workspace.create",
            place: &format!("workspace:{id}"),
            detail: json!({ "name": name }),
            ..audit::Entry::default()
        },
    )?;
    tx.changed(|c| c.everyone = true);
    Ok(id)
}

/// What can be changed on a workspace. Empty fields stay as they are.
#[derive(serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    #[serde(default)]
    pub name: Option<String>,
    /// `invited` or `team`.
    #[serde(default)]
    pub audience: Option<String>,
    /// `viewer` or `editor`.
    #[serde(default)]
    pub team_role: Option<String>,
}

pub fn change(tx: &Tx, pass: &Pass<need::Settings>, change: &Change) -> Result<(), Trouble> {
    let (workspace, team) = space(pass)?;
    let name = change.name.as_deref().map(name_of).transpose()?;
    open_to(
        tx,
        workspace,
        change.audience.as_deref(),
        change.team_role.as_deref(),
    )?;
    tx.db.execute(
        "UPDATE workspace SET name = coalesce(?2, name) WHERE id = ?1",
        params![workspace, name],
    )?;
    audit::write(
        tx.db,
        tx.now,
        &audit::Entry {
            team: Some(team),
            actor: Some(&pass.actor),
            credential: Some(&pass.credential),
            act: "workspace.change",
            place: &format!("workspace:{workspace}"),
            detail: json!({ "name": name, "audience": change.audience, "teamRole": change.team_role }),
            ..audit::Entry::default()
        },
    )?;
    tx.changed(|c| c.everyone = true);
    Ok(())
}

/// Sets who besides those with a role on it can open a workspace. Empty values stay as they are.
pub fn open_to(
    tx: &Tx,
    workspace: &str,
    audience: Option<&str>,
    team_role: Option<&str>,
) -> Result<(), Trouble> {
    let allowed = |value: Option<&str>, field: &str, values: [&str; 2]| match value {
        Some(value) if !values.contains(&value) => Err(Trouble::invalid_field(
            field,
            format!("{field} must be {} or {}", values[0], values[1]),
        )),
        _ => Ok(()),
    };
    allowed(audience, "audience", ["invited", "team"])?;
    allowed(team_role, "teamRole", ["viewer", "editor"])?;
    tx.db.execute(
        "UPDATE workspace SET audience = coalesce(?2, audience), team_role = coalesce(?3, team_role)
         WHERE id = ?1",
        params![workspace, audience, team_role],
    )?;
    Ok(())
}

/// Deleting only marks; the data stays until retention runs out.
pub fn remove(tx: &Tx, pass: &Pass<need::Settings>, removed: bool) -> Result<(), Trouble> {
    let (workspace, team) = space(pass)?;
    // `removed_at` of 0 means half cleaned up, and restoring would only bring back part of it.
    let done = tx.db.execute(
        "UPDATE workspace SET removed_at = ?2 WHERE id = ?1 AND removed_at IS NOT 0",
        params![workspace, removed.then_some(tx.now)],
    )?;
    if done == 0 {
        return Err(Trouble::not_found());
    }
    audit::write(
        tx.db,
        tx.now,
        &audit::Entry {
            team: Some(team),
            actor: Some(&pass.actor),
            credential: Some(&pass.credential),
            act: if removed {
                "workspace.remove"
            } else {
                "workspace.restore"
            },
            place: &format!("workspace:{workspace}"),
            ..audit::Entry::default()
        },
    )?;
    tx.changed(|c| c.everyone = true);
    Ok(())
}

/// The highest number of an item or question this person can see, and how many live items they see.
/// The server-wide number is not used, or people elsewhere would know someone is working.
pub fn visible(
    db: &Connection,
    now: i64,
    who: &Caller,
    workspace: &str,
) -> Result<(i64, i64), Trouble> {
    let mut readable = Readable::new(db, now, who, workspace);
    let (mut seq, mut items) = (0, 0);
    let groups: Vec<(String, i64, i64)> = db
        .prepare_cached(
            "SELECT root, max(seq), count(*) FILTER (WHERE deleted = 0) FROM item WHERE workspace = ?1 GROUP BY root
             UNION ALL
             SELECT root, max(seq), 0 FROM item_left WHERE workspace = ?1 GROUP BY root
             UNION ALL
             SELECT i.root, max(q.seq), 0 FROM question q
             JOIN item i ON i.workspace = q.workspace AND i.id = q.item
             WHERE q.workspace = ?1 GROUP BY i.root",
        )?
        .query_map([workspace], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (root, newest, count) in groups {
        if readable.root(&root)? {
            seq = seq.max(newest);
            items += count;
        }
    }
    Ok((seq, items))
}

pub fn info(
    db: &Connection,
    now: i64,
    who: &Caller,
    pass: &Pass<need::See>,
) -> Result<WorkspaceInfo, Trouble> {
    let (workspace, team) = space(pass)?;
    let Some(found) = &pass.path.workspace else {
        return Err(Trouble::not_found());
    };
    let name: Option<String> = db
        .query_row(
            "SELECT name FROM workspace WHERE id = ?1",
            [workspace],
            |r| r.get(0),
        )
        .optional()?;
    // Only lists what can be done on the whole workspace; rights on single items are asked when
    // acting.
    let acts = allowed(who, &pass.path);
    let can = Act::ALL_ACTS
        .iter()
        .filter(|&&act| acts.has(act))
        .map(|act| lower_first(&format!("{act:?}")))
        .collect();
    let (seq, items) = visible(db, now, who, workspace)?;
    Ok(WorkspaceInfo {
        id: workspace.into(),
        name: name.filter(|_| pass.whole()),
        team: team.into(),
        kind: found.kind.clone(),
        audience: found.audience.clone(),
        team_role: found.team_role.clone(),
        can,
        seq,
        items,
    })
}

/// Act names as the app reads them: `manageSecret`, `createWorkspace`.
fn lower_first(name: &str) -> String {
    let mut letters = name.chars();
    let first = letters.next().map(|letter| letter.to_ascii_lowercase());
    first.into_iter().chain(letters).collect()
}

/// Every workspace this person can enter.
pub fn list(db: &Connection, now: i64, who: &Caller) -> Result<Vec<WorkspaceInfo>, Trouble> {
    let ids: Vec<String> = db
        .prepare("SELECT id FROM workspace WHERE removed_at IS NULL ORDER BY name, id")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let access = Access { db, now };
    let mut found = vec![];
    for id in ids {
        match access.enter(who, &id) {
            Ok(pass) => found.push(info(db, now, who, &pass)?),
            Err(apivo_access::Denied::Broken(error)) => return Err(Trouble::Internal(error)),
            Err(_) => {}
        }
    }
    Ok(found)
}
