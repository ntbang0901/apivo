//! Creates an empty file next to workspace files, such as CSV data or `.gitignore`.

use std::{fs, io, path::Path};

use apivo_store::{is_portable, kind_of};

use super::{FilePath, is_env};
use crate::{ApiError, ctx::Ctx};

/// Creates the containing directories too.
pub(super) async fn create(ctx: Ctx, params: FilePath) -> Result<FilePath, ApiError> {
    let root = ctx.space()?.root.clone();
    ctx.files(move |_| Ok(add(&root, &params.path))).await?
}

fn add(root: &Path, wanted: &str) -> Result<FilePath, ApiError> {
    let parts: Vec<&str> = wanted.split('/').map(str::trim).collect();
    let path = parts.join("/");
    if !parts
        .iter()
        .all(|name| !name.is_empty() && is_portable(name))
    {
        return Err(ApiError::invalid(format!(
            "“{path}” cannot be used as a file name on every system"
        )));
    }
    let refused = || ApiError::refused(format!("cannot create {path} from here"));
    if parts.iter().any(|name| name.eq_ignore_ascii_case(".git")) || is_env(&path) {
        return Err(refused());
    }
    if kind_of(&path).is_some() || apivo_store::is_manifest_path(&path) {
        return Err(ApiError::refused(
            "this is where collections and environments live. Create them in the sidebar",
        ));
    }
    let failed = |error: io::Error| match error.kind() {
        io::ErrorKind::AlreadyExists => ApiError::refused(format!("{path} already exists")),
        _ => ApiError::refused(format!("cannot create {path}: {error}")),
    };
    let full = root.join(&path);
    let dir = full.parent().ok_or_else(refused)?;
    // The directory may be a symlink out of the workspace, so check the real place before creating
    // anything.
    let known = dir.ancestors().find(|dir| dir.exists()).unwrap_or(root);
    let real = known.canonicalize().map_err(failed)?;
    if !real.starts_with(root.canonicalize().map_err(failed)?) {
        return Err(refused());
    }
    fs::create_dir_all(dir).map_err(failed)?;
    fs::File::create_new(&full).map_err(failed)?;
    Ok(FilePath { path })
}
