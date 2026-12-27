//! Server tự dựng của s1post: giữ bản chung của cả nhóm.
//!
//! Đi từ ngoài vào: `listen` nhận kết nối, `door` hỏi khóa và quyền, `sync` và `account` làm việc, `data`
//! ghi xuống đĩa. Quyền hỏi ở đúng một chỗ, crate `s1post-access`.

pub mod account;
mod app;
pub mod audit;
mod changes;
pub mod clock;
pub mod command;
pub mod config;
pub mod data;
pub mod door;
mod hello;
mod invite;
mod listen;
pub mod log;
mod random;
pub mod sync;
#[cfg(feature = "testing")]
pub mod testing;
pub mod tls;

use std::{path::Path, sync::Arc, time::Duration};

pub use app::{App, Surroundings};
use config::Config;
use door::{Endpoint, error::Trouble};

/// Mọi đường của server. Router, lệnh `doors` và OpenAPI đều dựng từ đúng danh sách này.
pub fn endpoints() -> Vec<Endpoint> {
    [
        hello::endpoints(),
        account::endpoints(),
        sync::endpoints(),
        changes::endpoints(),
        audit::endpoints(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// Server đang nghe.
pub struct Running {
    pub app: Arc<App>,
    listening: listen::Listening,
    chores: tokio::task::JoinHandle<()>,
}

impl Running {
    pub fn address(&self) -> std::net::SocketAddr {
        self.listening.address
    }

    /// Tắt êm: thôi nhận, chờ lượt đang chạy, ghi nốt nhật ký rồi đóng kho.
    pub async fn stop(self) {
        self.listening.stop().await;
        self.chores.abort();
        let _ = self.chores.await;
        let after = self.app.clock.now() + 60_000;
        if let Err(error) = self.app.denials.flush(&self.app.store.writer, after).await {
            self.app
                .log
                .error(self.app.clock.now(), None, &error.to_string());
        }
    }
}

/// Mở kho ở `dir`, mở đời mới rồi mới mở cổng.
pub async fn start(dir: &Path, config: Config, around: Surroundings) -> Result<Running, Trouble> {
    if !command::is_set_up(dir)? {
        return Err(Trouble::conflict(
            "thư mục dữ liệu chưa được chuẩn bị, chạy s1post-server setup trước",
        ));
    }
    let tls = tls::Tls::open(dir, &config)?.map(Arc::new);
    let app = Arc::new(App::open(dir, config, around).await?);
    let router = door::router(&app, endpoints());
    let listening = listen::listen(app.clone(), router, tls.clone()).await?;
    let chores = tokio::spawn(chores(app.clone(), tls));
    Ok(Running {
        app,
        listening,
        chores,
    })
}

/// Việc định kỳ: dọn lúc mở và mỗi ngày, ghi lượt bị từ chối, đọc lại chứng chỉ đã đổi.
async fn chores(app: Arc<App>, tls: Option<Arc<tls::Tls>>) {
    const EVERY: Duration = Duration::from_secs(60);
    let mut cleaned_on = None;
    let mut tick = tokio::time::interval(EVERY);
    loop {
        tick.tick().await;
        let now = app.clock.now();
        let report = |error: Trouble| app.log.error(now, None, &error.to_string());
        if cleaned_on != Some(now / clock::DAY) {
            cleaned_on = Some(now / clock::DAY);
            if let Err(error) = data::clean::clean(&app.store, app.config.keep.into()).await {
                report(error);
            }
        }
        if let Err(error) = app.denials.flush(&app.store.writer, now).await {
            report(error);
        }
        if let Some(Err(error)) = tls.as_ref().map(|tls| tls.reload()) {
            report(error);
        }
    }
}
