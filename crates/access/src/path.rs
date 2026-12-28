use rusqlite::{OptionalExtension, params};
use serde::Deserialize;

use crate::Access;

/// Where an act happens, with every containing level looked up.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path {
    pub org: Option<String>,
    pub team: Option<String>,
    pub frozen: bool,
    pub policy: Policy,
    pub workspace: Option<Space>,
    /// ID and kind of the outermost item.
    pub root: Option<(String, String)>,
    pub crowd: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Space {
    pub id: String,
    pub kind: String,
    pub audience: String,
    pub team_role: String,
}

/// Team rules. They only take rights away, never add them.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Policy {
    pub block_export: bool,
    pub block_guests: bool,
    pub no_keys: bool,
}

impl Policy {
    /// Used when they cannot be read: the strictest rules.
    const STRICTEST: Self = Self {
        block_export: true,
        block_guests: true,
        no_keys: true,
    };
}

#[derive(Clone, Copy, Debug)]
pub enum On<'a> {
    Server,
    Team(&'a str),
    Crowd(&'a str),
    Workspace(&'a str),
    /// A workspace and the ID of an item in it.
    Item(&'a str, &'a str),
}

impl Access<'_> {
    /// Empty when the place does not exist.
    pub fn path(&self, on: On) -> rusqlite::Result<Option<Path>> {
        self.path_of(on, false)
    }

    pub(crate) fn path_of(&self, on: On, removed: bool) -> rusqlite::Result<Option<Path>> {
        let mut path = Path::default();
        let team: String = match on {
            On::Server => return Ok(Some(path)),
            On::Team(id) => id.to_owned(),
            On::Crowd(id) => {
                path.crowd = Some(id.into());
                let team = self
                    .db
                    .query_row("SELECT team FROM crowd WHERE id = ?1", [id], |r| r.get(0))
                    .optional()?;
                match team {
                    Some(team) => team,
                    None => return Ok(None),
                }
            }
            On::Workspace(id) | On::Item(id, _) => {
                let row = self
                    .db
                    .prepare_cached(
                        "SELECT team, kind, audience, team_role FROM workspace
                         WHERE id = ?1 AND (removed_at IS NOT NULL) = ?2",
                    )?
                    .query_row(params![id, removed], |r| {
                        let space = Space {
                            id: id.into(),
                            kind: r.get(1)?,
                            audience: r.get(2)?,
                            team_role: r.get(3)?,
                        };
                        Ok((r.get(0)?, space))
                    })
                    .optional()?;
                let Some((team, space)) = row else {
                    return Ok(None);
                };
                path.workspace = Some(space);
                if let On::Item(_, item) = on {
                    path.root = self
                        .db
                        .prepare_cached(
                            "SELECT r.id, r.kind FROM item i
                             JOIN item r ON r.workspace = i.workspace AND r.id = i.root
                             WHERE i.workspace = ?1 AND i.id = ?2",
                        )?
                        .query_row([id, item], |r| Ok((r.get(0)?, r.get(1)?)))
                        .optional()?;
                    if path.root.is_none() {
                        return Ok(None);
                    }
                }
                team
            }
        };
        let row = self
            .db
            .prepare_cached("SELECT org, state, policy FROM team WHERE id = ?1")?
            .query_row([&team], |r| {
                Ok((r.get(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))
            })
            .optional()?;
        let Some((org, state, policy)) = row else {
            return Ok(None);
        };
        path.org = org;
        path.frozen = state != "open";
        path.team = Some(team);
        path.policy = serde_json::from_str(&policy).unwrap_or(Policy::STRICTEST);
        Ok(Some(path))
    }
}
