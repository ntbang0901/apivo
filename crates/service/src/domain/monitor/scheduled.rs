//! Một lượt theo giờ, từ lúc tới lượt tới lúc chạy xong.

use std::time::Duration;

use s1post_local::now;
use s1post_monitor::keep_awake;
use s1post_store::Workspace;

use super::{
    after::after,
    conditions, locks,
    points::{MonitorPoint, PointOutcome},
    run::{Begun, Order, begin_held},
    turn::Due,
};
use crate::{
    ApiError, App,
    ctx::Ctx,
    domain::run::result::RunTrigger,
    space::{Space, lock},
};

/// Đang đợi mạng thì hỏi lại sau chừng này.
const RETRY: Duration = Duration::from_secs(2);

/// Workspace để chạy: cái đang mở thì dùng chung, không thì mở riêng cho lượt này.
async fn workspace_of(app: &App, id: &str) -> Result<Ctx, ApiError> {
    let space = match app.space(id) {
        // Mở bằng `attach` thì không ai nghe thay đổi, mà `monitor watch` giữ nó mở rất lâu.
        Some(space) if !space.is_watched() => {
            let (app, stale) = (app.clone(), space.clone());
            tokio::task::spawn_blocking(move || stale.edit(&app, |files| files.reload().map(drop)))
                .await??;
            space
        }
        Some(space) => space,
        None => {
            let row = app.db().workspace(id)?;
            let path = row
                .ok_or_else(|| ApiError::not_found("the app no longer knows this workspace"))?
                .path;
            let files = tokio::task::spawn_blocking(move || Workspace::open(path)).await??;
            Space::quiet(app, id.to_owned(), files)?
        }
    };
    Ok(Ctx {
        app: app.clone(),
        space: Some(space),
        monitor: None,
    })
}

/// Mốc giờ đã nhận rồi nên lượt không chạy nổi cũng phải được ghi lại.
fn blocked(app: &App, workspace: &str, monitor: &str, slot: i64, error: ApiError) {
    let point = MonitorPoint {
        at: now(),
        slot: Some(slot),
        outcome: PointOutcome::Blocked,
        note: error.message,
        ..MonitorPoint::default()
    };
    if let Err(error) = after(app, workspace, monitor, point) {
        app.diary()
            .note(&format!("monitor: {}", crate::diary::scrub(&error.message)));
    }
}

pub(super) async fn run_due(app: App, due: Due) {
    let key = due.key();
    run(&app, due).await;
    lock(&app.clock().pending).remove(&key);
}

async fn run(app: &App, mut due: Due) {
    let at_once = app.clock().at_once.clone();
    let _turn = at_once.acquire_owned().await;
    // Không có đường ra thì đợi một lúc rồi vẫn chạy, vì đích có thể là máy này.
    let waiting = tokio::time::Instant::now();
    let wait = conditions::network_wait(app);
    while !conditions::has_route(app) && waiting.elapsed() < wait {
        tokio::time::sleep(RETRY.min(wait / 10)).await;
    }
    // Nhận mốc sau khi đợi: tiến trình bị tắt trong lúc đợi thì lượt sau vẫn thấy mốc này.
    match due.claim(app) {
        Ok(true) => {}
        Ok(false) => return,
        Err(error) => {
            app.diary()
                .note(&format!("monitor: {}", crate::diary::scrub(&error.message)));
            return;
        }
    }
    let Due {
        workspace,
        monitor,
        slot,
        held,
        ..
    } = due;
    let _awake = keep_awake();
    let mut held = Some(held);
    // Máy ngủ giữa chừng thì chạy lại đúng một lần.
    for _ in 0..2 {
        let held = match held.take() {
            Some(held) => held,
            None => match locks::of_monitor(app, &workspace, &monitor) {
                Ok(Some(held)) => held,
                _ => return,
            },
        };
        let order = Order {
            trigger: RunTrigger::Schedule,
            slot: Some(slot),
            alone: true,
            timeout_ms: None,
            note: String::new(),
        };
        let begun = match workspace_of(app, &workspace).await {
            Ok(ctx) => begin_held(&ctx, &monitor, order, held).await,
            Err(error) => Err(error),
        };
        match begun {
            Ok(Begun::Running { done, .. }) => match done.await {
                Ok(Ok(point)) if point.outcome == PointOutcome::Slept => continue,
                // Không ghi được kết quả, chẳng hạn hết đĩa: nhật ký là chỗ còn lại để nói.
                Ok(Err(error)) => {
                    app.diary()
                        .note(&format!("monitor: {}", crate::diary::scrub(&error.message)));
                    return;
                }
                _ => return,
            },
            Ok(_) => return,
            Err(error) => {
                blocked(app, &workspace, &monitor, slot, error);
                return;
            }
        }
    }
}
