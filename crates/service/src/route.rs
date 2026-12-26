use std::{
    future::{Future, poll_fn},
    panic::{AssertUnwindSafe, catch_unwind},
    pin::Pin,
    sync::Arc,
    task::Poll,
};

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
        survive((self.handler)(ctx, params)).await
    }
}

/// Việc nào panic thì chỉ việc đó hỏng. Để panic đi tiếp thì nơi gọi đợi mãi một câu trả lời không bao
/// giờ tới.
async fn survive(mut work: Reply) -> Result<Value, ApiError> {
    poll_fn(|context| {
        let step = AssertUnwindSafe(|| work.as_mut().poll(context));
        catch_unwind(step).unwrap_or_else(|_| Poll::Ready(Err(ApiError::broken())))
    })
    .await
}

#[cfg(test)]
mod tests {
    use s1post_local::FileKey;

    use super::*;
    use crate::{App, ErrorCode, Options, Shell};

    #[tokio::test]
    async fn a_call_that_panics_still_gets_an_answer() {
        let dir = tempfile::tempdir().unwrap();
        let app = App::start(Options {
            data_dir: dir.path().into(),
            key: Arc::new(FileKey(dir.path().join("key"))),
            shell: Shell::Off,
            program: None,
            bin_dirs: vec![],
        })
        .unwrap();
        let ctx = Ctx {
            app,
            space: None,
            monitor: None,
        };
        let route = Route::new("thu", |_: Ctx, _: Nothing| async {
            tokio::task::yield_now().await;
            Ok("không phải số".parse::<u32>().unwrap())
        });
        let error = route.call(ctx, Value::Null).await.unwrap_err();
        assert_eq!(error.code, ErrorCode::Internal);
        assert!(error.message.contains("nhật ký"), "{}", error.message);
    }
}
