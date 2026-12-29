//! Runs `pm.*` scripts in QuickJS.
//!
//! A script cannot open the network, read files or get secrets by itself. All of that goes through [`Host`], where the caller decides.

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
mod veil;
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
pub use veil::{COVERED, Veil};

/// A function installing more APIs into a new environment, after this crate's framework is ready.
pub type Extension = for<'js> fn(&Ctx<'js>) -> rquickjs::Result<()>;

/// Generates the value of a dynamic variable such as `$guid`. `None` when there is no such name.
pub type DynamicVariables = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// The name of the global holding modules for `require()`: a name to a `(module, exports, require) => void` function.
pub const MODULE_REGISTRY: &str = "__apivoModules";

#[derive(Clone)]
pub struct EngineConfig {
    /// The limit for the whole environment, in bytes. A large response adds room according to its size.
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
