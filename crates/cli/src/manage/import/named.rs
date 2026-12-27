//! `--name`: tên cho thứ được nhập, khi nguồn chỉ cho đúng một thứ.

use anyhow::Result;
use s1post_shared::import::{
    plan::Plan,
    writer::{ImportDone, Take},
};
use s1post_store::{Kind, Workspace};

use super::choose;
use crate::{
    fail::Fail,
    manage::{find, space::Space},
};

/// Kiểm trước khi ghi, để tên không đặt được thì workspace còn nguyên.
pub fn only_one(plan: &Plan, files: &Workspace, place: Option<&str>, name: &str) -> Result<()> {
    if find::normal(name).is_empty() {
        return Err(Fail::usage("tên không được để trống").into());
    }
    let mut collections = 0;
    let mut environments = 0;
    let mut lone = 0;
    for choice in choose::all(plan, files, place, false) {
        let row = plan.rows.iter().find(|row| row.id == choice.file);
        let Some(Ok(bundle)) = row.map(|row| &row.outcome) else {
            continue;
        };
        let taken = |all: &[Take]| all.iter().filter(|take| **take != Take::Skip).count();
        collections += taken(&choice.collections);
        environments += taken(&choice.environments) + usize::from(choice.dotenv.is_some());
        lone += bundle.requests.len() + bundle.others.len();
    }
    // Không chọn chỗ thì mọi request lẻ vào chung một collection mới.
    let groups = match place {
        Some(_) => lone,
        None => usize::from(lone > 0),
    };
    let count = match collections + groups {
        0 => environments,
        count => count,
    };
    if count > 1 {
        return Err(Fail::usage(format!(
            "--name chỉ dùng khi nhập một thứ, còn các nguồn này cho {count}"
        ))
        .into());
    }
    Ok(())
}

pub fn rename(space: &mut Space, done: &ImportDone, name: &str) -> Result<()> {
    let main = done
        .items
        .iter()
        .find(|item| item.kind != Kind::Environment)
        .or_else(|| done.items.first());
    let Some(item) = main else {
        return Ok(());
    };
    let mut doc = space.files.get(&item.id)?.doc.as_ref().clone();
    doc.set_name(find::normal(name));
    space.files.save(&item.id, doc, None)?;
    Ok(())
}
