use std::sync::Arc;

use s1post_local::Db;
use s1post_store::{StoreError, Workspace};

use crate::{ApiError, App, AppEvent, ErrorCode, space::Space};

/// Ai đang gọi: app, và workspace mà cửa sổ gọi đang mở.
#[derive(Clone)]
pub(crate) struct Ctx {
    pub app: App,
    pub(crate) space: Option<Arc<Space>>,
}

impl Ctx {
    pub fn space(&self) -> Result<&Arc<Space>, ApiError> {
        self.space
            .as_ref()
            .ok_or_else(|| ApiError::new(ErrorCode::NoWorkspace, "chưa mở workspace nào"))
    }

    pub fn db(&self) -> &Db {
        self.app.db()
    }

    /// Đọc hoặc sửa file của workspace. Chạy ở luồng riêng vì đĩa có thể chậm. Thay đổi nào
    /// `work` gây ra cũng được báo cho mọi cửa sổ.
    pub async fn files<T, F>(&self, work: F) -> Result<T, ApiError>
    where
        T: Send + 'static,
        F: FnOnce(&mut Workspace) -> Result<T, StoreError> + Send + 'static,
    {
        let space = self.space()?.clone();
        let app = self.app.clone();
        let done = tokio::task::spawn_blocking(move || space.edit(&app, work)).await?;
        Ok(done?)
    }

    /// Báo cho mọi cửa sổ đang mở workspace này.
    pub fn emit(&self, event: AppEvent) {
        self.app
            .emit(self.space.as_ref().map(|space| space.id.clone()), event);
    }
}
