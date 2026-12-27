//! Giá trị riêng và bí mật mà máy này giữ cho một workspace, để `run` và `send` dùng như app.

use anyhow::Result;
use s1post_core::Scope;
use s1post_shared::{
    values::{Layer, Values},
    workspace::local_id,
};
use s1post_store::Workspace;

use crate::vault;

/// `None` khi máy này chưa giữ gì, như máy CI.
pub fn stacked(files: &Workspace, layers: &[Layer]) -> Result<Option<Scope>> {
    let Some(db) = vault::open()? else {
        return Ok(None);
    };
    let workspace = local_id(&db, files)?;
    let values = Values {
        db: &db,
        workspace: &workspace,
    };
    Ok(Some(values.stack(layers)?))
}
