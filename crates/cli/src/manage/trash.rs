//! Deletes through the app's trash, so mistakes can be undone.

use anyhow::Result;
use s1post_shared::trash::{folder, record, throw as remove};

use super::space::Space;
use crate::machine;

/// Returns the sentence telling the user where to get it back.
pub fn throw(space: &mut Space, ids: &[String]) -> Result<String> {
    let data = machine::data_dir()?;
    let (workspace, known) = match space.db()? {
        Some(db) => (space.local_id(db)?.to_owned(), true),
        None => (space.files.manifest().id.clone(), false),
    };
    let bin = folder(&data, &workspace);
    let (thrown, failure) = remove(&mut space.files, ids, &bin);
    if known && let Some(db) = space.db()? {
        record(db, &workspace, &thrown)?;
    }
    if let Some(error) = failure {
        return Err(error.into());
    }
    Ok(match known {
        true => "You can restore it from the app's trash".to_owned(),
        false => format!("The files were moved to {}", bin.display()),
    })
}
