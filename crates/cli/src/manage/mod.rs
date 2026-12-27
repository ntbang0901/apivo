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
mod migrate;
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
use s1post_local::ChangeKind;
use time::UtcOffset;

use crate::args::{CollectionCommand, ManageCommand};
use out::Out;

/// Mở workspace, chạy lệnh sửa nó, rồi ghi lịch sử kể cả khi lệnh hỏng giữa chừng.
macro_rules! edit {
    ($chosen:expr, |$space:ident| $command:expr) => {{
        let mut owned = space::open($chosen, None)?;
        let before = owned.snapshot();
        let $space = &mut owned;
        let code = $command.await;
        owned.keep_history(before, None);
        code
    }};
}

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
            // Đường dẫn gõ vào có thể nằm trong workspace khác thư mục đang đứng.
            let mut space = space::open(chosen, args.place.as_deref())?;
            let before = space.snapshot();
            let code = lint::run(&args, &space, &out);
            if args.fix {
                space.files.reload()?;
                space.keep_history(before, None);
            }
            code
        }
        ManageCommand::Env { command, .. } => {
            edit!(chosen, |space| variables::env(command, space, &out))
        }
        ManageCommand::Globals { command, .. } => {
            edit!(chosen, |space| variables::globals(command, space, &out))
        }
        // Dựng workspace ở chỗ được chỉ, nên không cần đang đứng trong workspace nào.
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
            edit!(chosen, |space| items::collection(command, space, &out))
        }
        ManageCommand::Folder { command, .. } => {
            edit!(chosen, |space| items::folder(command, space, &out))
        }
        ManageCommand::Request { command, .. } => {
            edit!(chosen, |space| items::request(command, space, &out))
        }
        ManageCommand::Example { command, .. } => {
            edit!(chosen, |space| example::run(command, space, &out))
        }
    }
}
