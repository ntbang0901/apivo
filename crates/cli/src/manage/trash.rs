//! Xóa qua thùng rác của app, để lỡ tay thì lấy lại được.

use anyhow::Result;
use s1post_shared::trash::{folder, record, throw as remove};

use super::space::Space;
use crate::machine;

/// Trả về câu nói cho người dùng biết lấy lại ở đâu.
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
        true => "Lấy lại được trong thùng rác của app".to_owned(),
        false => format!("File đã được chuyển vào {}", bin.display()),
    })
}
