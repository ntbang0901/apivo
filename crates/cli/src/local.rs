//! The local values and secrets this machine holds for a workspace, so `run` and `send` use them as the app does.

use anyhow::Result;
use s1post_core::Scope;
use s1post_shared::{
    values::{Layer, Values},
    workspace::local_id,
};
use s1post_store::Workspace;

use crate::vault;

/// `None` when this machine holds nothing yet, as on a CI machine.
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
