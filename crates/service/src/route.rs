use std::{future::Future, pin::Pin, sync::Arc};

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::{
    ApiError,
    bindings::{Signature, Types},
    ctx::Ctx,
};

type Reply = Pin<Box<dyn Future<Output = Result<Value, ApiError>> + Send>>;

/// Một phương thức giao diện gọi được: tên, việc phải làm, và kiểu của tham số và kết quả.
pub(crate) struct Route {
    pub method: &'static str,
    handler: Box<dyn Fn(Ctx, Value) -> Reply + Send + Sync>,
    pub describe: fn(&mut Types) -> Signature,
}

/// Tham số của phương thức không cần tham số.
#[derive(Debug, Deserialize, TS)]
pub(crate) struct Nothing {}

impl Route {
    pub fn new<P, R, F, Fut>(method: &'static str, handler: F) -> Self
    where
        P: DeserializeOwned + TS + Send + 'static,
        R: Serialize + TS + 'static,
        F: Fn(Ctx, P) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<R, ApiError>> + Send + 'static,
    {
        let handler = Arc::new(handler);
        Self {
            method,
            handler: Box::new(move |ctx, params| {
                let handler = handler.clone();
                Box::pin(async move {
                    let params = match params {
                        Value::Null => Value::Object(Map::new()),
                        params => params,
                    };
                    let params = serde_json::from_value(params)
                        .map_err(|error| ApiError::invalid(format!("{method}: {error}")))?;
                    Ok(serde_json::to_value(handler(ctx, params).await?)?)
                })
            }),
            describe: |types| types.signature::<P, R>(),
        }
    }

    pub async fn call(&self, ctx: Ctx, params: Value) -> Result<Value, ApiError> {
        (self.handler)(ctx, params).await
    }
}
