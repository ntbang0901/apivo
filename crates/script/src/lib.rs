//! Chạy script `pm.*` trong QuickJS.
//!
//! Script không tự mở mạng, đọc file hay lấy secret được. Mọi việc đó đi qua [`Host`], nơi bên gọi quyết định.

mod assets;
mod bodies;
mod changes;
mod control;
mod decode;
mod engine;
mod event_loop;
mod expression;
mod host;
mod memory;
mod native;
mod outcome;
mod run;
mod script;
mod session;
mod timers;
mod wire;
mod worker;

use std::sync::Arc;

use rquickjs::Ctx;

pub use decode::text as decode_text;
pub use engine::{Clock, Engine, Environment, Hold};
pub use host::{
    CookieCall, DatasetAsked, DatasetCall, DatasetQuery, Host, HostError, LogLevel, RunCall,
    RunReply, SendReply, VaultCall,
};
pub use outcome::{NextRequest, Outcome, ScriptError, TestResult, TestStatus, Visualizer};
pub use script::{Context, CookieView, Phase, ResponseView, Script};

/// Hàm cài thêm API vào một môi trường mới, sau khi phần khung của crate này đã sẵn sàng.
pub type Extension = for<'js> fn(&Ctx<'js>) -> rquickjs::Result<()>;

/// Sinh giá trị cho biến động như `$guid`. `None` khi không có tên đó.
pub type DynamicVariables = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// Tên biến toàn cục giữ module cho `require()`: tên sang hàm `(module, exports, require) => void`.
pub const MODULE_REGISTRY: &str = "__s1postModules";

#[derive(Clone)]
pub struct EngineConfig {
    /// Giới hạn cho cả môi trường, tính bằng byte. Có response lớn thì được thêm theo cỡ của nó.
    pub memory_limit: usize,
    pub stack_limit: usize,
    pub dynamic: DynamicVariables,
    pub extensions: Vec<Extension>,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            memory_limit: 256 * 1024 * 1024,
            stack_limit: 1024 * 1024,
            dynamic: Arc::new(|_| None),
            extensions: vec![],
        }
    }
}
