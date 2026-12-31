//! Commands that work on a workspace without opening the app.

mod change;
mod describe;
mod example;
mod export;
mod filter;
pub(crate) mod find;
mod guard;
mod import;
mod init;
mod input;
mod items;
mod lint;
mod migrate;
pub(crate) mod out;
mod safe;
mod score;
mod scripts;
mod search;
pub(crate) mod space;
mod spec;
mod trash;
mod turn;
mod variables;
mod view;
mod workspace;

use anyhow::Result;
use apivo_local::ChangeKind;
use time::UtcOffset;

use crate::args::{CollectionCommand, ManageCommand};
use out::Out;

/// Opens the workspace and runs the command. Editing commands record history, even when they fail midway.
macro_rules! with {
    ($chosen:expr, $command:ident.$edits:ident(), |$space:ident| $run:expr) => {{
        let edits = $command.$edits();
        let mut owned = match edits {
            true => space::open_to_edit($chosen, None)?,
            false => space::open($chosen, None)?,
        };
        let before = edits.then(|| owned.snapshot());
        let $space = &mut owned;
        let code = $run.await;
        if let Some(before) = before {
            owned.keep_history(before, None);
        }
        code
    }};
}

/// Returns the exit code.
pub async fn run(command: ManageCommand, offset: UtcOffset) -> Result<u8> {
    let common = command.common().clone();
    let out = Out::new(&common);
    let chosen = common.workspace.as_deref();
    match command {
        ManageCommand::Workspace { command, .. } => {
            workspace::run(command, chosen, &out, offset).await
        }
        ManageCommand::Describe(args) => describe::run(&args, chosen, &out),
        ManageCommand::Status(args) => init::status(&args, chosen, &out),
        ManageCommand::Init(args) => init::init(&args, &out).await,
        ManageCommand::Search(args) => search::run(&args, &out),
        ManageCommand::Spec { command, .. } => spec::run(command, chosen, &out).await,
        ManageCommand::Import(args) => {
            let mut space = space::open_to_edit(chosen, None)?;
            let before = space.snapshot();
            let code = import::run(&args, &mut space, &out).await;
            space.keep_history(before, Some(ChangeKind::Imported));
            code
        }
        ManageCommand::Export(args) => {
            let space = space::open(chosen, None)?;
            export::run(&args, &space, &out)
        }
        ManageCommand::Convert(args) => export::convert(&args, &out).await,
        ManageCommand::Lint(args) => {
            // A typed path may lie in a different workspace than the current folder.
            let open = match args.fix {
                true => space::open_to_edit,
                false => space::open,
            };
            let mut space = open(chosen, args.place.as_deref())?;
            let before = space.snapshot();
            let code = lint::run(&args, &space, &out);
            if args.fix {
                space.files.reload()?;
                space.keep_history(before, None);
            }
            code
        }
        ManageCommand::Env { command, .. } => {
            with!(chosen, command.edits(), |space| variables::env(
                command, space, &out
            ))
        }
        ManageCommand::Globals { command, .. } => {
            with!(chosen, command.edits(), |space| variables::globals(
                command, space, &out
            ))
        }
        // Sets up a workspace where told, so there is no need to be inside one.
        ManageCommand::Collection {
            command:
                CollectionCommand::Migrate {
                    source,
                    output,
                    skip_secrets,
                },
            ..
        } => migrate::run(&source, &output, skip_secrets, &common, &out).await,
        ManageCommand::Collection { command, .. } => {
            with!(chosen, command.edits(), |space| items::collection(
                command, space, &out
            ))
        }
        ManageCommand::Folder { command, .. } => {
            with!(chosen, command.edits(), |space| items::folder(
                command, space, &out
            ))
        }
        ManageCommand::Request { command, .. } => {
            with!(chosen, command.edits(), |space| items::request(
                command, space, &out
            ))
        }
        ManageCommand::Example { command, .. } => {
            with!(chosen, command.edits(), |space| example::run(
                command, space, &out
            ))
        }
    }
}
