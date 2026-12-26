//! Các lệnh làm việc với workspace mà không mở app.

mod find;
mod out;
mod space;
mod trash;
mod variables;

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
    }
}
