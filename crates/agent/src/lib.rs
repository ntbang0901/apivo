//! What an AI agent may do with a workspace. Both doors, the app and `apivo mcp`, share this.

pub mod fence;
pub mod guide;
pub mod patch;
pub mod policy;
pub mod tools;
pub mod wire;

/// Stands where a secret value would, in everything an agent reads.
pub const COVERED: &str = "•••";
