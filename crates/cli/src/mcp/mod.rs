//! `apivo mcp`: speaks MCP over stdio and carries each tool call to the running app, or does it here
//! when the app is closed. The app may open, close or update mid-session without the agent noticing.

mod line;
mod server;

use std::path::PathBuf;

use anyhow::{Context, Result};
use apivo_store::Workspace;
use clap::Args;
use rmcp::ServiceExt;

#[derive(Args, Debug)]
pub struct McpArgs {
    /// The workspace to work on. Defaults to the one holding the current folder, else the one open in
    /// the app
    #[arg(long, value_name = "FOLDER", help_heading = "Options")]
    workspace: Option<PathBuf>,
}

/// The workspace named, else the one around the current folder.
fn folder(given: Option<PathBuf>) -> Option<String> {
    let given = given.or_else(|| {
        let here = std::env::current_dir().ok()?;
        let found = here
            .ancestors()
            .find(|place| Workspace::is_workspace(place));
        found.map(PathBuf::from)
    })?;
    let full = std::path::absolute(&given).unwrap_or(given);
    Some(full.display().to_string())
}

pub async fn run(args: McpArgs) -> Result<u8> {
    let data_dir = crate::machine::data_dir()?;
    let server = server::Server::new(folder(args.workspace), data_dir);
    let running = server
        .serve((tokio::io::stdin(), tokio::io::stdout()))
        .await
        .context("could not start the MCP server")?;
    running.waiting().await?;
    Ok(0)
}
