//! Xóa phần tử khỏi workspace mà vẫn lấy lại được.

use std::path::{Path, PathBuf};

use s1post_local::{Db, TrashEntry, now};
use s1post_store::{Doc, Kind, Removed, StoreError, Workspace, new_id};
use serde::{Deserialize, Serialize};

use crate::Error;

/// Thùng rác nằm ngoài workspace, để thứ đã xóa không bị commit lên Git.
pub fn folder(data_dir: &Path, workspace: &str) -> PathBuf {
    data_dir.join("trash").join(workspace)
}

/// Ghi nhận những phần tử vừa xóa. Trả về ID của chúng trong thùng rác.
pub fn record(db: &Db, workspace: &str, thrown: &[Thrown]) -> Result<Vec<String>, Error> {
    let mut ids = vec![];
    for one in thrown {
        let id = new_id();
        let kind = serde_json::to_value(one.origin.kind)?;
        db.add_trash(&TrashEntry {
            id: id.clone(),
            workspace: workspace.to_owned(),
            removed_at: now(),
            kind: kind.as_str().unwrap_or_default().to_owned(),
            name: one.removed.name.clone(),
            origin: serde_json::to_value(&one.origin)?,
        })?;
        ids.push(id);
    }
    Ok(ids)
}

/// Những gì cần để đưa một phần tử về chỗ cũ, và để nói cho người dùng biết nó từng ở đâu.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Origin {
    pub item: String,
    pub kind: Kind,
    pub parent: Option<String>,
    pub index: Option<usize>,
    pub path: PathBuf,
    /// Chỉ có ở request.
    #[serde(default)]
    pub method: Option<String>,
    #[serde(default)]
    pub trail: Vec<String>,
    #[serde(default)]
    pub inside: usize,
    #[serde(default)]
    pub workspace_name: String,
    #[serde(default)]
    pub workspace_path: Option<PathBuf>,
}

/// Một phần tử vừa rời khỏi cây mà thùng rác chưa ghi nhận.
pub struct Thrown {
    pub removed: Removed,
    pub origin: Origin,
}

/// Chuyển các phần tử vào `folder`. Hỏng giữa chừng thì trả về cả những gì đã chuyển lẫn lỗi.
pub fn throw(
    files: &mut Workspace,
    ids: &[String],
    folder: &Path,
) -> (Vec<Thrown>, Option<StoreError>) {
    let mut thrown = vec![];
    for id in ids {
        let trail = trail(files, id);
        let inside = count(files, id);
        let method = match files.get(id).map(|entry| entry.doc.as_ref()) {
            Ok(Doc::Request(doc)) => Some(doc.method.clone()),
            _ => None,
        };
        match files.remove(id, folder) {
            Ok(removed) => thrown.push(Thrown {
                origin: Origin {
                    item: removed.id.clone(),
                    kind: removed.kind,
                    parent: removed.place.parent.clone(),
                    index: removed.place.index,
                    path: removed.path.clone(),
                    method,
                    trail,
                    inside,
                    workspace_name: files.manifest().name.clone(),
                    workspace_path: Some(files.root().to_owned()),
                },
                removed,
            }),
            // Phần tử nằm trong một folder vừa bị xóa thì đã đi cùng folder đó.
            Err(StoreError::NotFound(_)) if !thrown.is_empty() => {}
            Err(error) => return (thrown, Some(error)),
        }
    }
    (thrown, None)
}

/// Tên các cấp chứa phần tử, collection đứng đầu.
fn trail(files: &Workspace, id: &str) -> Vec<String> {
    let line = files.lineage(id);
    let above = line.iter().skip(1).rev();
    above.map(|entry| entry.doc.name().to_owned()).collect()
}

fn count(files: &Workspace, id: &str) -> usize {
    let mut waiting = vec![id];
    let mut count = 0;
    while let Some(id) = waiting.pop() {
        if let Ok(entry) = files.get(id) {
            count += entry.children.len();
            waiting.extend(entry.children.iter().map(String::as_str));
        }
    }
    count
}
