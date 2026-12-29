//! The rules for syncing a workspace with a server, and the state machine that runs them.
//!
//! This crate neither calls the network nor opens files: [`Engine`] hands out the call to send and
//! takes the answer, and everything involving the disk goes through [`Disk`]. That way the app, the
//! command line and the simulation run exactly the same rules.
//!
//! Every "why" comment here stands for text once lost in the simulation. Do not trim them.

mod beside;
mod engine;
mod files;
mod ops;
mod plan;
mod rules;
mod state;

pub use beside::{Beside, FILE, file_id};
pub use engine::{Call, Change, ChangeKind, Engine, Heard, Report, Step, Why};
pub use files::Tracked;
pub use ops::{operations, sendable};
pub use plan::{Plan, reconcile, top_down};
pub use rules::Notes;
#[cfg(feature = "broken-rules")]
pub use rules::break_rule;
pub use state::{
    Applying, Asking, Base, Delta, Disk, GLOBALS, Head, Held, MANIFEST, Node, Reason, Refusal,
    Refused, Snapshot, State, Trouble,
};
