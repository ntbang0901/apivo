//! The way in: each route is an [`Endpoint`] that declares its key when built, and there is no
//! other way to attach a route to the router. The router, the `doors` command and OpenAPI all come
//! from that one list.

mod body;
mod call;
mod dispatch;
mod endpoint;
pub mod error;
mod gate;
pub mod limit;
pub mod openapi;

pub use body::{drain, json, params};
pub use call::{Call, Spot};
pub(crate) use dispatch::foreign_origin;
pub use dispatch::{Peer, router};
pub use endpoint::{Door, Endpoint, Shape};

/// Where rights are asked, taken from `{ws}` and `{id}` in the path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Server,
    /// The team in the `team` query, or else the caller's team.
    Team,
    Workspace,
    /// A workspace deleted but not yet cleaned up.
    Removed,
    /// Can enter the workspace: view all of it, or have rights on a few items inside.
    Inside,
    /// The item at `{id}`, or in the `item` query.
    Item,
}
