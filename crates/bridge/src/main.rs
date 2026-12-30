use std::{error::Error, io::Write, net::Ipv4Addr, path::PathBuf, sync::Arc, time::Duration};

use apivo_bridge::{Bridge, new_token, router};
use apivo_local::FileKey;
use apivo_service::{App, Options, Shell};
use clap::Parser;
use tokio::{io::AsyncReadExt, net::TcpListener};

/// Runs the app core and opens the UI in a browser on this machine.
#[derive(Parser)]
struct Args {
    /// The app data folder. Do not use the real app's folder while experimenting.
    #[arg(long)]
    data: PathBuf,
    /// 0 lets the operating system choose.
    #[arg(long, default_value_t = 4170)]
    port: u16,
    /// Folder of the built UI.
    #[arg(long)]
    dist: Option<PathBuf>,
    /// Access token. A new one is generated when empty.
    #[arg(long)]
    token: Option<String>,
    /// Enables the built-in terminal, running the shell at this path. Off by default, because anyone
    /// with the token could then run commands on this machine.
    #[arg(long)]
    shell: Option<PathBuf>,
    /// Lets the apivo command be installed into this folder. Repeatable, preferred folder first.
    #[arg(long)]
    bin: Vec<PathBuf>,
    /// Exits when stdin closes, so it does not outlive the program that started it.
    #[arg(long)]
    stop_with_stdin: bool,
    /// Do not run monitors on schedule, so tests trigger each run with `apivo monitor tick`.
    #[arg(long)]
    no_clock: bool,
    /// Runs this program in place of every coding agent, so tests need none installed.
    #[cfg(debug_assertions)]
    #[arg(long)]
    agent: Option<PathBuf>,
}

fn main() -> Result<(), Box<dyn Error>> {
    let runtime = tokio::runtime::Runtime::new()?;
    let served = runtime.block_on(serve(Args::parse()));
    // Dropping the runtime waits for blocking tasks, and reading stdin or writing to a terminal
    // whose shell does not read never finishes. Leave some time for file writes in progress.
    runtime.shutdown_timeout(Duration::from_secs(2));
    served
}

async fn serve(args: Args) -> Result<(), Box<dyn Error>> {
    let app = App::start(Options {
        key: Arc::new(FileKey(args.data.join("key"))),
        data_dir: args.data,
        shell: args.shell.map_or(Shell::Off, Shell::Program),
        program: program(),
        bin_dirs: args.bin,
    })?;
    app.diary().watch_panics();
    #[cfg(debug_assertions)]
    if let Some(agent) = args.agent {
        app.use_fake_agent(agent);
    }
    app.listen_for_agents();
    app.keep_backup_copies();
    match args.no_clock {
        // The UI still has to hear when another process has just run a monitor.
        true => app.hear_others(),
        false => app.keep_time(),
    }
    let token = match args.token {
        Some(token) => token,
        None => new_token()?,
    };
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, args.port)).await?;
    let port = listener.local_addr()?.port();
    println!("http://127.0.0.1:{port}/#token={token}");
    std::io::stdout().flush()?;
    let bridge = Bridge {
        app: app.clone(),
        token,
        dist: args.dist,
    };
    let serving = axum::serve(listener, router(bridge));
    tokio::select! {
        result = serving => result?,
        () = closed(), if args.stop_with_stdin => {}
        result = tokio::signal::ctrl_c() => result?,
    }
    // Agents run in groups of their own, which nothing else would end.
    app.end_agents();
    Ok(())
}

/// The `apivo` command built next to this program.
fn program() -> Option<PathBuf> {
    let beside = format!("apivo{}", std::env::consts::EXE_SUFFIX);
    let beside = std::env::current_exe().ok()?.with_file_name(beside);
    beside.is_file().then_some(beside)
}

async fn closed() {
    let mut stdin = tokio::io::stdin();
    let mut buffer = [0; 256];
    while stdin.read(&mut buffer).await.is_ok_and(|count| count > 0) {}
}
