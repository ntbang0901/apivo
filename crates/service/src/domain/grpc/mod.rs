//! Request gRPC: đọc định nghĩa, gọi, và gửi thêm tin vào luồng đang mở.

mod around;
mod ask;
mod call;
pub(crate) mod carry;
mod definition;
mod disk;
mod files;
mod link;
mod report;
mod source;
mod watch;

use s1post_store::{Doc, GrpcDefinition, GrpcDoc, StoreError, Workspace};
use serde::Deserialize;
use ts_rs::TS;

use crate::{
    ApiError,
    ctx::Ctx,
    domain::request::{Place, plan::Plan},
    route::Route,
};

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("grpc.definition", definition::definition),
        Route::new("grpc.shape", definition::shape),
        Route::new("grpc.sample", definition::sample),
        Route::new("grpc.add", files::add),
        Route::new("grpc.call", call::call),
        Route::new("grpc.say", call::say),
        Route::new("grpc.finish", call::finish),
    ]
}

/// Request gRPC đang soạn.
#[derive(Clone, Deserialize, TS)]
pub(crate) struct GrpcCompose {
    pub doc: GrpcDoc,
    #[serde(flatten)]
    pub place: Place,
}

impl GrpcCompose {
    async fn plan(&self, ctx: &Ctx) -> Result<Plan, ApiError> {
        let doc = Doc::Grpc(Box::new(self.doc.clone()));
        Plan::keeping(ctx, doc, &self.place).await
    }

    /// Định nghĩa đang có hiệu lực: của request, không thì của folder hay collection gần nhất.
    async fn definition(&self, ctx: &Ctx) -> Result<Effective, ApiError> {
        let own = self.doc.definition.clone();
        let place = self.place.clone();
        ctx.files(move |files| Effective::read(files, own, &place))
            .await
    }
}

struct Effective {
    definition: GrpcDefinition,
    /// Tên collection hay folder đặt định nghĩa. `None` khi request tự đặt hoặc không ai đặt.
    from: Option<String>,
}

impl Effective {
    fn read(
        files: &mut Workspace,
        own: Option<GrpcDefinition>,
        place: &Place,
    ) -> Result<Self, StoreError> {
        if let Some(definition) = own {
            return Ok(Self {
                definition,
                from: None,
            });
        }
        let saved = place.item.as_ref().filter(|id| files.get(id).is_ok());
        let home = match saved {
            Some(id) => files.get(id)?.parent.clone(),
            None => place.parent.clone().filter(|id| files.get(id).is_ok()),
        };
        let line = home.map(|id| files.lineage(&id)).unwrap_or_default();
        let found = line.iter().find_map(|entry| {
            let group = match entry.doc.as_ref() {
                Doc::Collection(doc) => &doc.grpc,
                Doc::Folder(doc) => &doc.grpc,
                _ => return None,
            };
            let definition = group.definition.clone()?;
            Some(Self {
                definition,
                from: Some(entry.doc.name().to_owned()),
            })
        });
        Ok(found.unwrap_or(Self {
            definition: GrpcDefinition::default(),
            from: None,
        }))
    }

    /// Lấy từ file và link. Ngược lại thì hỏi server.
    fn uses_files(&self) -> bool {
        !self.definition.reflection && !self.definition.files.is_empty()
    }
}
