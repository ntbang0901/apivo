//! The `apivo monitor` command. Calls the app core directly, so vault, tokens, secret masking and history are those
//! app.

mod args;
mod change;
mod columns;
mod copies;
mod find;
mod flags;
mod get;
mod keep;
mod list;
mod one;
mod read;
mod run;
mod scripts;
pub(crate) mod session;
mod show;

use anyhow::Result;
use time::UtcOffset;

pub use args::MonitorArgs;
use args::MonitorCommand as Command;
use session::Session;

/// Returns the exit code.
pub async fn run(args: MonitorArgs, offset: UtcOffset) -> Result<u8> {
    let at = args.workspace;
    let time = show::Time(offset);
    let open = || Session::open(&at);
    match args.command {
        Command::List(args) => list::list(&open().await?, &args, time).await,
        Command::Get(args) => get::get(&open().await?, &args, time).await,
        Command::Create(args) => change::create(&open().await?, *args, time).await,
        Command::Update(args) => change::update(&open().await?, *args).await,
        Command::Pause(args) => change::enable(&open().await?, &args, false).await,
        Command::Resume(args) => change::enable(&open().await?, &args, true).await,
        Command::Delete(args) => change::delete(&open().await?, &args).await,
        Command::Restore(args) => change::restore(&open().await?, &args).await,
        Command::Vault(args) => copies::vault(&open().await?, &args).await,
        Command::Run(args) => run::run(&open().await?, &args).await,
        Command::Runs(args) => read::runs(&open().await?, &args, time).await,
        Command::Metrics(args) => read::metrics(&open().await?, &args, time).await,
        Command::Watch(args) => keep::watch(&at, &args, time).await,
        Command::Background { command } => keep::background(&command).await,
        Command::Tick(args) => keep::tick(&args).await,
    }
}
