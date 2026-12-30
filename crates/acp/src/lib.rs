//! The client side of the Agent Client Protocol, version 1: JSON-RPC, one message per line, with an
//! agent that runs as a child process. Everything an agent says is untrusted: lines are bounded, what
//! is not understood is dropped and reported, and an agent that floods or breaks the protocol is cut
//! off. Knows nothing about the app.

mod client;
mod process;
mod update;
mod wire;

pub use client::{
    CallError, Capabilities, Client, Incoming, McpServer, RpcError, Session, settings_in,
};
pub use process::{Launch, Process};
pub use update::{
    Choice, ChoiceKind, Command, Content, Mode, Modes, Permission, PlanEntry, Setting,
    SettingChoice, ToolLine, Update, Usage,
};
pub use wire::Closed;

/// The only protocol version spoken here.
pub const PROTOCOL: u16 = 1;
