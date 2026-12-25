//! Lấy collection và môi trường từ một workspace khác.

use std::collections::HashMap;

use s1post_store::{Doc, Kind, Place, StoreError, Tree, Workspace};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{TreeView, place, read};
use crate::{ApiError, ctx::Ctx};

pub(super) async fn peek(_: Ctx, params: place::FolderPath) -> Result<TreeView, ApiError> {
    let files = read(place::expand(&params.path)?).await?;
    Ok(TreeView::of(&files)?)
}

#[derive(Deserialize, TS)]
pub(crate) struct TakeItems {
    /// Thư mục của workspace kia.
    path: String,
    /// Collection và môi trường muốn lấy.
    ids: Vec<String>,
}

#[derive(Serialize, TS)]
pub(crate) struct TakenItems {
    /// ID các bản chép, để hoàn tác.
    ids: Vec<String>,
}

/// Chép vào cuối danh sách. Giá trị bí mật và giá trị riêng của máy không đi theo.
pub(super) async fn take(ctx: Ctx, params: TakeItems) -> Result<TakenItems, ApiError> {
    let other = read(place::expand(&params.path)?).await?;
    ctx.files(move |files| {
        let mut ids = vec![];
        let result = copy(&other, files, &params.ids, &mut ids);
        // Hỏng giữa chừng thì bỏ những gì vừa chép, để không để lại một nửa.
        if result.is_err() {
            let trash = std::env::temp_dir().join(s1post_store::new_id());
            for id in &ids {
                let _ = files.remove(id, &trash);
            }
            let _ = std::fs::remove_dir_all(trash);
        }
        result.map(|()| TakenItems { ids })
    })
    .await
}

fn copy(
    from: &Workspace,
    to: &mut Workspace,
    wanted: &[String],
    ids: &mut Vec<String>,
) -> Result<(), StoreError> {
    let mut copied = HashMap::new();
    for id in with_bases(from, wanted)? {
        let mut tree = from.tree(&id)?;
        if let Doc::Environment(doc) = tree.doc.as_ref() {
            let mut doc = doc.clone();
            doc.extends = doc.extends.and_then(|base| copied.get(&base).cloned());
            tree = Tree {
                doc: Doc::Environment(doc).into(),
                ..tree
            };
        }
        let new = to.insert(&tree, &Place::default())?;
        ids.push(new.clone());
        copied.insert(id, new);
    }
    Ok(())
}

/// Môi trường dựa trên môi trường khác thì phải lấy cả cái nó dựa vào, cái được dựa đứng trước.
fn with_bases(from: &Workspace, wanted: &[String]) -> Result<Vec<String>, StoreError> {
    let mut all: Vec<String> = vec![];
    for id in wanted {
        let mut chain = vec![];
        let mut next = Some(id.clone());
        while let Some(id) = next.filter(|id| !chain.contains(id) && !all.contains(id)) {
            let entry = match from.get(&id) {
                Ok(entry) => entry,
                // Cái được dựa vào đã bị xóa từ trước thì bản chép cũng không có nó.
                Err(_) if !chain.is_empty() => break,
                Err(error) => return Err(error),
            };
            if let Some(problem) = &entry.problem {
                return Err(StoreError::Broken(problem.message.clone()));
            }
            if !matches!(entry.kind, Kind::Collection | Kind::Environment) {
                return Err(StoreError::Refused(
                    "chỉ lấy được cả collection hoặc cả môi trường".into(),
                ));
            }
            next = match entry.doc.as_ref() {
                Doc::Environment(doc) => doc.extends.clone(),
                _ => None,
            };
            chain.push(id);
        }
        all.extend(chain.into_iter().rev());
    }
    Ok(all)
}
