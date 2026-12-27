//! `s1post collection migrate`: đổi một file collection thành thư mục file YAML, mỗi request một
//! file. Thư mục đó là một workspace, vì đó là dạng duy nhất app và mọi lệnh đọc được.

use std::{fs, path, path::Path};

use anyhow::{Context, Result};
use s1post_local::ChangeKind;
use s1post_shared::workspace::local_id;
use s1post_store::Workspace;

use super::{import, out::Out, space::Space, workspace};
use crate::{
    args::{Common, ImportArgs},
    fail::Fail,
    vault,
};

pub async fn run(
    source: &str,
    output: &Path,
    skip_secrets: bool,
    common: &Common,
    out: &Out,
) -> Result<u8> {
    let output = path::absolute(output).with_context(|| output.display().to_string())?;
    let existing = Workspace::is_workspace(&output);
    let was_there = output.exists();
    if !existing && was_there && !is_empty(&output) {
        return Err(Fail::usage(format!(
            "{} không trống và cũng không phải workspace. Chọn một thư mục trống",
            output.display()
        ))
        .into());
    }
    // Đọc thử trước, để file hỏng không để lại một workspace rỗng. Stdin chỉ đọc được một lần.
    if source != "-" {
        import::check(source).await?;
    }
    let files = match existing {
        true => Workspace::open(&output).with_context(|| output.display().to_string())?,
        false => workspace::start(&output, &workspace::folder_title(&output))?,
    };
    let args = ImportArgs {
        sources: vec![source.to_owned()],
        into: None,
        name: None,
        format: None,
        option: vec![],
        replace: false,
        skip_secrets,
        dry_run: false,
        strict: false,
        insecure: false,
        ssl_extra_ca_certs: vec![],
        common: common.clone(),
    };
    let mut space = Space::of(files);
    let before = space.snapshot();
    let done = import::run(&args, &mut space, out).await;
    match &done {
        Ok(_) => space.keep_history(before, Some(ChangeKind::Imported)),
        Err(_) if !existing => undo(&space, &output, was_there)?,
        Err(_) => {}
    }
    done
}

fn is_empty(dir: &Path) -> bool {
    dir.read_dir()
        .is_ok_and(|mut entries| entries.next().is_none())
}

/// Chỉ gọi khi thư mục trống lúc bắt đầu, nên mọi thứ trong đó là của lần này.
fn undo(space: &Space, output: &Path, was_there: bool) -> Result<()> {
    if let Some(db) = vault::open()? {
        db.erase_workspace(&local_id(&db, &space.files)?)?;
    }
    fs::remove_dir_all(output)?;
    if was_there {
        fs::create_dir(output)?;
    }
    Ok(())
}
