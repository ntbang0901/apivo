//! `s1post collection migrate`: converts a collection file into a folder of YAML files, one per request.
//! That folder is a workspace, since that is the only form the app and every command read.

use std::{fs, path, path::Path};

use anyhow::{Context, Result};
use s1post_local::ChangeKind;
use s1post_shared::workspace::local_id;
use s1post_store::Workspace;

use super::{
    import,
    out::Out,
    space::{self, Space},
    workspace,
};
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
            "{} is not empty and is not a workspace. Choose an empty folder",
            output.display()
        ))
        .into());
    }
    // Read it first, so a broken file leaves no empty workspace. Stdin can be read only once.
    if source != "-" {
        import::check(source).await?;
    }
    let mut space = match existing {
        true => space::edit_at(&output)?,
        false => Space::of(workspace::start(
            &output,
            &workspace::folder_title(&output),
        )?),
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

/// Only called when the folder was empty at the start, so everything in it is from this run.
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
