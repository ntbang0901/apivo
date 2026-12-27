use std::sync::Arc;

use s1post_local::{ChangeKind, Db};
use s1post_store::{StoreError, Workspace};

use crate::{
    ApiError, App, AppEvent, AppSettings, ErrorCode,
    domain::{monitor::OfMonitor, workspace},
    space::Space,
};

/// Ai đang gọi: app, và workspace mà cửa sổ gọi đang mở.
#[derive(Clone)]
pub(crate) struct Ctx {
    pub app: App,
    pub(crate) space: Option<Arc<Space>>,
    /// Đang chạy cho một monitor.
    pub(crate) monitor: Option<Arc<OfMonitor>>,
}

impl Ctx {
    pub fn space(&self) -> Result<&Arc<Space>, ApiError> {
        self.space
            .as_ref()
            .ok_or_else(|| ApiError::new(ErrorCode::NoWorkspace, "chưa mở workspace nào"))
    }

    /// Cài đặt áp cho việc đang làm: monitor có cách gửi riêng.
    pub fn settings(&self) -> Arc<AppSettings> {
        match &self.monitor {
            Some(of) => of.settings.clone(),
            None => self.app.settings(),
        }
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
        self.files_as(None, work).await
    }

    /// Như [`Ctx::files`], và ghi vào lịch sử thay đổi lý do của những gì đổi.
    pub async fn files_as<T, F>(&self, reason: Option<ChangeKind>, work: F) -> Result<T, ApiError>
    where
        T: Send + 'static,
        F: FnOnce(&mut Workspace) -> Result<T, StoreError> + Send + 'static,
    {
        let space = self.space()?.clone();
        let app = self.app.clone();
        let edit = move || space.edit_as(&app, reason, work);
        let done = tokio::task::spawn_blocking(edit).await?;
        Ok(done?)
    }

    /// Làm việc với cơ sở dữ liệu ở luồng riêng, vì dữ liệu có thể rất dài.
    pub async fn blocking<T, F>(&self, work: F) -> Result<T, ApiError>
    where
        T: Send + 'static,
        F: FnOnce(&Ctx) -> Result<T, ApiError> + Send + 'static,
    {
        let ctx = self.clone();
        tokio::task::spawn_blocking(move || work(&ctx)).await?
    }

    /// Để làm việc với workspace ở thư mục này. `None` là workspace đang mở.
    pub async fn at(&self, root: Option<String>) -> Result<Self, ApiError> {
        match root {
            Some(root) => workspace::visit(self, &root).await,
            None => Ok(self.clone()),
        }
    }

    /// Báo cho mọi cửa sổ đang mở workspace này.
    pub fn emit(&self, event: AppEvent) {
        self.app
            .emit(self.space.as_ref().map(|space| space.id.clone()), event);
    }
}
