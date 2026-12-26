//! Các lệnh làm việc với workspace mà không mở app.

mod change;
mod example;
mod find;
mod input;
mod items;
mod out;
mod safe;
mod space;
mod trash;
mod variables;
mod view;

use anyhow::Result;

use crate::args::ManageCommand;
use out::Out;

/// Trả về mã thoát.
pub async fn run(command: ManageCommand) -> Result<u8> {
    let common = command.common().clone();
    let out = Out::new(&common);
    let chosen = common.workspace.as_deref();
    match command {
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
