//! Các lệnh làm việc với workspace mà không mở app.

mod change;
mod describe;
mod example;
mod export;
mod filter;
pub(crate) mod find;
mod import;
mod init;
mod input;
mod items;
mod lint;
pub(crate) mod out;
mod safe;
mod score;
mod scripts;
mod search;
pub(crate) mod space;
mod trash;
mod variables;
mod view;
mod workspace;

use anyhow::Result;
use time::UtcOffset;

use crate::args::ManageCommand;
use out::Out;

/// Trả về mã thoát.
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
        ManageCommand::Import(args) => {
            let mut space = space::open(chosen, None)?;
            import::run(&args, &mut space, &out).await
        }
        ManageCommand::Export(args) => {
            let space = space::open(chosen, None)?;
            export::run(&args, &space, &out)
        }
        ManageCommand::Convert(args) => export::convert(&args, &out).await,
        ManageCommand::Lint(args) => {
            // Đường dẫn gõ vào có thể nằm trong workspace khác thư mục đang đứng.
            let space = space::open(chosen, args.place.as_deref())?;
            lint::run(&args, &space, &out)
        }
        ManageCommand::Env { command, .. } => {
            let mut space = space::open(chosen, None)?;
            variables::env(command, &mut space, &out).await
        }
        ManageCommand::Globals { command, .. } => {
            let mut space = space::open(chosen, None)?;
            variables::globals(command, &mut space, &out).await
        }
        ManageCommand::Collection { command, .. } => {
            let mut space = space::open(chosen, None)?;
            items::collection(command, &mut space, &out).await
        }
        ManageCommand::Folder { command, .. } => {
            let mut space = space::open(chosen, None)?;
            items::folder(command, &mut space, &out).await
        }
        ManageCommand::Request { command, .. } => {
            let mut space = space::open(chosen, None)?;
            items::request(command, &mut space, &out).await
        }
        ManageCommand::Example { command, .. } => {
            let mut space = space::open(chosen, None)?;
            example::run(command, &mut space, &out).await
        }
    }
}
