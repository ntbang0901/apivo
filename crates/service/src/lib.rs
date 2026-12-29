//! Everything the UI asks for goes through one door: [`App::call`].
//!
//! This crate does not know where the UI runs. The Tauri window, the development browser and the
//! self-hosted server all call the same methods and hear the same events.

mod app;
mod bindings;
mod blob;
mod ctx;
mod diary;
mod domain;
mod error;
mod event;
mod live;
mod network;
mod route;
mod settings;
mod space;
mod values;
mod visualizer;

pub use app::{App, Options};
pub use bindings::bindings;
pub use blob::{Blob, BlobReply};
pub use diary::Diary;
pub use domain::agent::{AgentClient, Call, Caller, Consent, Outcome, socket_path};
pub use domain::{
    command_line::usual_bin_dirs,
    monitor::{Conditions, MonitorPoint, PointItem, PointOutcome, RUN_LIMITS},
    run::result::RunTrigger,
    terminal::Shell,
};
pub use error::{ApiError, ErrorCode};
pub use event::{AppEvent, Envelope, Events};
pub use settings::{AppSettings, Language};
