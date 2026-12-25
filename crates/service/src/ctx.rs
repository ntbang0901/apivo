use std::{path::PathBuf, sync::Arc};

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

    /// Làm việc với một workspace khác, theo thư mục của nó. Nó đang mở thì dùng chung, chưa mở thì
    /// chỉ mở cho việc này.
    pub async fn at(&self, root: Option<String>) -> Result<Self, ApiError> {
        let Some(root) = root.map(PathBuf::from) else {
            return Ok(self.clone());
        };
        if let Some(space) = self.app.space_at(&root) {
            return Ok(Self {
                app: self.app.clone(),
                space: Some(space),
            });
        }
        if !Workspace::is_workspace(&root) {
            return Err(ApiError::not_found(format!(
                "không thấy workspace ở {}",
                root.display()
            )));
        }
        let files = tokio::task::spawn_blocking(move || Workspace::open(root)).await??;
        Ok(Self {
            app: self.app.clone(),
            space: Some(Space::open(&self.app, files)?),
        })
    }

    /// Báo cho mọi cửa sổ đang mở workspace này.
    pub fn emit(&self, event: AppEvent) {
        self.app
            .emit(self.space.as_ref().map(|space| space.id.clone()), event);
    }
}
