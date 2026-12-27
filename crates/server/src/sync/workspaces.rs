//! Tạo, đổi, xóa workspace và kể thông tin của nó.

use rusqlite::{Connection, OptionalExtension, params};
use s1post_access::{Access, Act, Caller, Pass, allowed, need};
use s1post_wire::WorkspaceInfo;
use serde_json::json;

use super::{Readable, space};
use crate::{audit, data::Tx, door::error::Trouble, random};

const LONGEST_NAME: usize = 200;

pub fn name_of(name: &str) -> Result<&str, Trouble> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > LONGEST_NAME {
        return Err(Trouble::invalid_field("name", "tên dài từ 1 tới 200 ký tự"));
    }
    Ok(name)
}

/// Người tạo được làm Admin của workspace, kẻo tạo xong lại không vào được.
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
                    "ID chỉ gồm chữ không dấu, số, gạch và chấm",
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
        return Err(Trouble::conflict("ID workspace này đã có người dùng"));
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

/// Những gì đổi được của một workspace. Trường trống thì giữ nguyên.
#[derive(serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    #[serde(default)]
    pub name: Option<String>,
    /// `invited` hoặc `team`.
    #[serde(default)]
    pub audience: Option<String>,
    /// `viewer` hoặc `editor`.
    #[serde(default)]
    pub team_role: Option<String>,
}

pub fn change(tx: &Tx, pass: &Pass<need::Settings>, change: &Change) -> Result<(), Trouble> {
    let (workspace, team) = space(pass)?;
    let name = change.name.as_deref().map(name_of).transpose()?;
    let allowed = |value: &Option<String>, field: &str, values: [&str; 2]| match value {
        Some(value) if !values.contains(&value.as_str()) => Err(Trouble::invalid_field(
            field,
            format!("{field} là {} hoặc {}", values[0], values[1]),
        )),
        _ => Ok(()),
    };
    allowed(&change.audience, "audience", ["invited", "team"])?;
    allowed(&change.team_role, "teamRole", ["viewer", "editor"])?;
    tx.db.execute(
        "UPDATE workspace SET name = coalesce(?2, name), audience = coalesce(?3, audience),
             team_role = coalesce(?4, team_role) WHERE id = ?1",
        params![workspace, name, change.audience, change.team_role],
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

/// Xóa chỉ là đánh dấu; dữ liệu còn nguyên tới khi quá hạn giữ.
pub fn remove(tx: &Tx, pass: &Pass<need::Settings>, removed: bool) -> Result<(), Trouble> {
    let (workspace, team) = space(pass)?;
    // `removed_at` bằng 0 là đã dọn dở, lấy lại thì chỉ còn một phần.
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

/// Số lớn nhất của phần tử hay câu hỏi mà người này thấy được, và số phần tử còn sống họ thấy. Không
/// dùng số chung của server, kẻo người ở chỗ khác biết có ai đó đang làm việc.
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
    // Chỉ kể việc làm được trên cả workspace; quyền trên từng phần tử hỏi lúc làm.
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

/// Tên việc như app đọc: `manageSecret`, `createWorkspace`.
fn lower_first(name: &str) -> String {
    let mut letters = name.chars();
    let first = letters.next().map(|letter| letter.to_ascii_lowercase());
    first.into_iter().chain(letters).collect()
}

/// Mọi workspace người này vào được.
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
            Err(s1post_access::Denied::Broken(error)) => return Err(Trouble::Internal(error)),
            Err(_) => {}
        }
    }
    Ok(found)
}
