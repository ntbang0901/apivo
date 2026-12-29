use std::sync::Arc;

use apivo_local::{ChangeKind, Db};
use apivo_store::{StoreError, Workspace};

use crate::{
    ApiError, App, AppEvent, AppSettings, ErrorCode,
    domain::{agent::Seat, monitor::OfMonitor, workspace},
    space::Space,
};

/// Who is calling: the app, and the workspace open in the calling window.
#[derive(Clone)]
pub(crate) struct Ctx {
    pub app: App,
    pub(crate) space: Option<Arc<Space>>,
    /// Running on behalf of a monitor.
    pub(crate) monitor: Option<Arc<OfMonitor>>,
    /// Running on behalf of an AI agent.
    pub(crate) agent: Option<Arc<Seat>>,
}

impl Ctx {
    pub fn space(&self) -> Result<&Arc<Space>, ApiError> {
        self.space
            .as_ref()
            .ok_or_else(|| ApiError::new(ErrorCode::NoWorkspace, "no workspace is open"))
    }

    /// Settings for the work at hand: monitors send their own way.
    pub fn settings(&self) -> Arc<AppSettings> {
        match &self.monitor {
            Some(of) => of.settings.clone(),
            None => self.app.settings(),
        }
    }

    pub fn db(&self) -> &Db {
        self.app.db()
    }

    /// Reads or changes workspace files, on a separate thread since disks can be slow. Every change
    /// `work` causes is reported to all windows.
    pub async fn files<T, F>(&self, work: F) -> Result<T, ApiError>
    where
        T: Send + 'static,
        F: FnOnce(&mut Workspace) -> Result<T, StoreError> + Send + 'static,
    {
        self.files_as(None, work).await
    }

    /// Like [`Ctx::files`], and records in the change history why things changed.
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

    /// Works with the database on a separate thread, since data can be long.
    pub async fn blocking<T, F>(&self, work: F) -> Result<T, ApiError>
    where
        T: Send + 'static,
        F: FnOnce(&Ctx) -> Result<T, ApiError> + Send + 'static,
    {
        let ctx = self.clone();
        tokio::task::spawn_blocking(move || work(&ctx)).await?
    }

    /// To work with the workspace in this directory. `None` means the open one.
    pub async fn at(&self, root: Option<String>) -> Result<Self, ApiError> {
        match root {
            Some(root) => workspace::visit(self, &root).await,
            None => Ok(self.clone()),
        }
    }

    /// Tells every window that has this workspace open.
    pub fn emit(&self, event: AppEvent) {
        self.app
            .emit(self.space.as_ref().map(|space| space.id.clone()), event);
    }
}
