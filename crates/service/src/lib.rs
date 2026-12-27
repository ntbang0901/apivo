//! Mọi việc giao diện nhờ làm, gọi qua một cửa duy nhất: [`App::call`].
//!
//! Crate này không biết giao diện chạy ở đâu. Cửa sổ Tauri, trình duyệt lúc phát triển và server tự
//! dựng đều gọi cùng các phương thức và nghe cùng các sự kiện.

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
pub use domain::{
    command_line::usual_bin_dirs,
    monitor::{Conditions, MonitorPoint, PointItem, PointOutcome, RUN_LIMITS},
    run::result::RunTrigger,
    terminal::Shell,
};
pub use error::{ApiError, ErrorCode};
pub use event::{AppEvent, Envelope, Events};
pub use settings::{AppSettings, Language};
