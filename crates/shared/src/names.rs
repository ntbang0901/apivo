//! Names for copies.

use s1post_store::{Kind, StoreError, Workspace};

/// "Create order (copy)", then "Create order (copy 2)".
pub fn copy_name(files: &Workspace, id: &str, typed: Option<&str>) -> Result<String, StoreError> {
    let entry = files.get(id)?;
    let name = typed.unwrap_or_else(|| entry.doc.name());
    let siblings = match &entry.parent {
        Some(parent) => files.get(parent)?.children.as_slice(),
        None if entry.kind == Kind::Environment => files.environments(),
        None if entry.kind == Kind::Dataset => files.datasets(),
        None if entry.kind == Kind::Mock => files.mocks(),
        None => files.collections(),
    };
    let taken = |name: &str| {
        let mut others = siblings.iter().filter_map(|id| files.get(id).ok());
        others.any(|entry| entry.doc.name() == name)
    };
    // When the original is unnamed, do not leave a leading space.
    let first = format!("{name} (copy)").trim_start().to_owned();
    if !taken(&first) {
        return Ok(first);
    }
    Ok((2..)
        .map(|number| format!("{name} (copy {number})").trim_start().to_owned())
        .find(|name| !taken(name))
        .unwrap_or(first))
}
