//! Monitor: chạy lại một collection theo lịch và giữ kết quả từng lượt. File trong workspace nói chạy
//! gì; máy này giữ việc có chạy hay không và những gì đã xảy ra.

mod after;
pub(crate) mod background;
mod changes;
mod check;
pub(crate) mod clock;
mod conditions;
mod config;
mod context;
mod due;
mod edit;
mod locks;
mod metrics;
mod needs;
mod outcome;
mod points;
mod purge;
mod run;
mod scheduled;
mod scripts;
mod turn;
pub(crate) mod vault;
mod view;

pub(crate) use clock::Clock;
pub use conditions::Conditions;
pub use config::RUN_LIMITS;
pub(crate) use context::OfMonitor;
pub use points::{MonitorPoint, PointItem, PointOutcome};
pub(crate) use purge::purge;

use s1post_store::Problem;

use crate::{ApiError, App, route::Route};

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("monitor.list", view::list),
        Route::new("monitor.read", view::read),
        Route::new("monitor.save", edit::save),
        Route::new("monitor.remove", edit::remove),
        Route::new("monitor.restore", edit::restore),
        Route::new("monitor.enable", edit::enable),
        Route::new("monitor.next", edit::next),
        Route::new("monitor.changes", changes::changes),
        Route::new("monitor.check", check::check),
        Route::new("monitor.run", run::run_now),
        Route::new("monitor.points", points::points),
        Route::new("monitor.metrics", metrics::metrics),
        Route::new("monitor.allowVault", vault::allow),
        Route::new("monitor.forgetVault", vault::forget),
        Route::new("monitor.vaultScripts", scripts::list),
        Route::new("monitor.allowScripts", scripts::allow),
        Route::new("background.status", background::status),
        Route::new("background.on", background::on),
        Route::new("background.off", background::off),
    ]
}

/// Vì sao file của monitor không đọc được, kèm chỗ phải sửa.
fn unreadable_file(problem: &Problem) -> String {
    let place = match (problem.line, problem.column) {
        (Some(line), Some(column)) => format!("line {line}, column {column}: "),
        (Some(line), None) => format!("line {line}: "),
        (None, _) => String::new(),
    };
    format!("{place}{}", problem.message)
}

/// Có lượt đang chạy ở bất kỳ tiến trình nào. Lần chạy còn ghi "đang chạy" mà không ai giữ khóa thì
/// tiến trình của nó đã chết.
pub(crate) fn is_running(app: &App, workspace: &str) -> Result<bool, ApiError> {
    for (space, monitor) in app.db().running_monitors()? {
        if space == workspace && locks::of_monitor(app, workspace, &monitor)?.is_none() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Nơi giá trị chép từ két cho một monitor được cất.
pub(crate) fn copy_owner(workspace: &str, monitor: &str) -> String {
    format!("monitor/{workspace}/{monitor}")
}
