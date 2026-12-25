//! Mọi việc giao diện nhờ làm, gọi qua một cửa duy nhất: [`App::call`].
//!
//! Crate này không biết giao diện chạy ở đâu. Cửa sổ Tauri, trình duyệt lúc phát triển và server tự
//! dựng đều gọi cùng các phương thức và nghe cùng các sự kiện.

mod app;
mod bindings;
mod ctx;
mod domain;
mod error;
mod event;
mod network;
mod route;
mod settings;
mod space;
mod values;

pub use app::{App, Blob, Options};
pub use bindings::bindings;
pub use error::{ApiError, ErrorCode};
pub use event::{AppEvent, Envelope};
pub use settings::AppSettings;
