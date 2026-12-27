//! Monitor: chạy lại một collection theo lịch và giữ kết quả từng lượt. File trong workspace nói chạy
//! gì; máy này giữ việc có chạy hay không và những gì đã xảy ra.

mod after;
pub(crate) mod background;
mod check;
pub(crate) mod clock;
mod conditions;
mod context;
mod edit;
mod locks;
mod points;
mod run;
pub(crate) mod vault;

pub(crate) use clock::Clock;
pub use conditions::Conditions;
pub(crate) use context::OfMonitor;
pub use points::{MonitorPoint, PointItem, PointOutcome};

use crate::route::Route;

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("monitor.list", edit::list),
        Route::new("monitor.read", edit::read),
        Route::new("monitor.save", edit::save),
        Route::new("monitor.remove", edit::remove),
        Route::new("monitor.restore", edit::restore),
        Route::new("monitor.enable", edit::enable),
        Route::new("monitor.next", edit::next),
        Route::new("monitor.changes", edit::changes),
        Route::new("monitor.check", check::check),
        Route::new("monitor.run", run::run_now),
        Route::new("monitor.points", points::points),
        Route::new("monitor.metrics", points::metrics),
        Route::new("monitor.allowVault", vault::allow),
        Route::new("monitor.forgetVault", vault::forget),
        Route::new("background.status", background::status),
        Route::new("background.on", background::on),
        Route::new("background.off", background::off),
    ]
}

/// Nơi giá trị chép từ két cho một monitor được cất.
pub(crate) fn copy_owner(workspace: &str, monitor: &str) -> String {
    format!("monitor/{workspace}/{monitor}")
}
