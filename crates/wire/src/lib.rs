//! What the app, the command line and the server share: message shapes, error shapes, and the rules
//! for accepting or refusing a change. Touches no disk or network, so the real server and the
//! simulation run exactly the same rules.
//!
//! Every JSON key is camelCase.

mod account;
mod error;
mod exchange;
mod history;
mod item;
mod judge;
mod team;
mod upkeep;

pub use upkeep::{
    BackupFile, BackupState, Days, HealthCheck, ServerProblem, ServerSettings, ServerStatus,
    SettingFrom, WouldForget,
};

pub use account::{
    AccountInfo, AccountKind, AuditLine, ClientKind, CurrentKey, Hello, KeyInfo, KeyLimits, Login,
    Me, NewKey, RoleInfo, ServiceAccount, SessionInfo, ShortToken, SignedIn, TeamInfo,
    TokenRequest, WorkspaceInfo,
};
pub use error::{ErrorBody, ErrorCode, ErrorInfo};
pub use exchange::{Answer, At, News, Page, Pull, Push, Recalled, Remote};
pub use history::{Epoch, Feed, Head, Version, shared_until};
pub use item::{Asked, Content, Op, Outcome, Place, Question, digest, fault, holds_secret};
pub use judge::{Rights, Row, Tree, Verdict, Want, judge};
pub use team::{
    CollectionName, Invitation, MemberInfo, Members, OnlinePerson, Overview, WorkspacePeople,
    WorkspacePerson, WorkspaceSize,
};

/// Upper bound of one push pack and one pull page.
pub const MAX_OPS: usize = 500;
pub const MAX_PACK_BYTES: usize = 8 * 1024 * 1024;
