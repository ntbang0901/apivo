//! Danh sách method và kiểu của một request gRPC, từ file hay bằng cách hỏi server.

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use s1post_grpc::{Problem, Schema, Service, Shape};
use s1post_grpc_call::{
    Hint, NEEDS_TLS, NOT_TLS, Reading, build_head, descriptor_set, read_address, reflect, sendable,
};
use s1post_runner::{
    ItemOutcome,
    call::{Answer, Call, CallError, Caller},
};
use s1post_store::Doc;
use serde::{Deserialize, Serialize};
use serde_json::json;
use ts_rs::TS;

use super::{Effective, GrpcCompose, source};
use crate::{
    ApiError,
    ctx::Ctx,
    domain::{
        console::{ConsoleBody, Level},
        request::{plan::Plan, recorder::Recorder},
    },
    space::lock,
};

#[derive(Deserialize, TS)]
#[ts(optional_fields, rename = "GrpcDefinitionParams")]
pub(super) struct Params {
    request: GrpcCompose,
    /// Bỏ bản đã giữ, đọc hoặc hỏi lại.
    refresh: Option<bool>,
    /// Chưa giữ bản nào thì hỏi server.
    ask: Option<bool>,
    /// App tự hỏi lúc rời ô địa chỉ, không phải người dùng bấm.
    auto: Option<bool>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "GrpcSource")]
pub(super) enum SourceKind {
    Files,
    #[default]
    Server,
}

#[derive(Debug, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "GrpcAddress")]
pub(super) struct AddressView {
    reading: Option<Reading>,
    /// Scheme đến từ biến này nên nút khóa không đổi được.
    variable: Option<String>,
    missing: Vec<String>,
    error: Option<String>,
}

#[derive(Debug, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "GrpcDefinitionView", optional_fields)]
pub(super) struct View {
    address: AddressView,
    source: SourceKind,
    /// Collection hay folder đặt định nghĩa.
    from: Option<String>,
    /// `None` khi chưa có định nghĩa.
    key: Option<String>,
    services: Vec<Service>,
    problems: Vec<Problem>,
    files: Vec<String>,
    #[ts(type = "number")]
    fetched_at: Option<i64>,
    /// Vì sao chưa có danh sách method.
    error: Option<String>,
    hint: Option<Hint>,
}

impl View {
    fn show(&mut self, schema: &Arc<Schema>) {
        self.key = Some(source::show(schema));
        self.services = schema.services();
    }
}

/// Tên biến đứng đầu địa chỉ khi chính nó mang scheme.
fn scheme_variable(raw: &str, filled: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.contains("://") || !filled.contains("://") {
        return None;
    }
    let (name, _) = raw.strip_prefix("{{")?.split_once("}}")?;
    Some(name.to_owned())
}

pub(super) async fn definition(ctx: Ctx, params: Params) -> Result<View, ApiError> {
    let compose = params.request;
    let refresh = params.refresh.unwrap_or(false);
    let effective = compose.definition(&ctx).await?;
    let plan = compose.plan(&ctx).await?;
    let mut view = View {
        from: effective.from.clone(),
        ..View::default()
    };
    let url = address(&ctx, &plan, &compose.doc.url, &mut view.address).await?;

    if effective.uses_files() {
        view.source = SourceKind::Files;
        let loaded = source::load(&ctx, &effective.definition, refresh).await?;
        view.files.clone_from(&loaded.files);
        view.problems.clone_from(&loaded.problems);
        match &loaded.schema {
            Some(schema) => view.show(schema),
            None => view.error = Some(loaded.why_not()),
        }
        return Ok(view);
    }

    let Some(origin) = url else {
        return Ok(view);
    };
    let space = ctx.space()?.id.clone();
    if !refresh && show_kept(&ctx, &space, &origin, &mut view)? {
        return Ok(view);
    }
    if !params.ask.unwrap_or(false)
        || params.auto.unwrap_or(false) && !may_ask(&ctx, &compose).await?
    {
        return Ok(view);
    }
    match ask(&ctx, &plan, &effective).await? {
        Ok(files) => {
            let set = descriptor_set(&files);
            ctx.db().keep_grpc_schema(&space, &origin, &set)?;
            let schema = Schema::from_files(&files);
            view.fetched_at = Some(s1post_local::now());
            view.problems = schema.unusable().to_vec();
            view.show(&Arc::new(schema));
        }
        Err(reason) => {
            view.hint = match reason.as_str() {
                NOT_TLS => Some(Hint::UsePlain),
                NEEDS_TLS => Some(Hint::UseTls),
                _ => None,
            };
            view.error = Some(reason);
            // Hỏi lại không được thì danh sách đang có vẫn dùng tiếp được.
            if refresh {
                show_kept(&ctx, &space, &origin, &mut view)?;
            }
        }
    }
    Ok(view)
}

/// Đưa bản đã giữ của server vào `view`. `false` khi chưa giữ hoặc bản giữ không đọc được.
fn show_kept(ctx: &Ctx, space: &str, origin: &str, view: &mut View) -> Result<bool, ApiError> {
    let Some(kept) = ctx.db().grpc_schema(space, origin)? else {
        return Ok(false);
    };
    match Schema::from_set(&kept.descriptor) {
        Ok(schema) => {
            view.fetched_at = Some(kept.fetched_at);
            view.problems = schema.unusable().to_vec();
            view.show(&Arc::new(schema));
            Ok(true)
        }
        Err(problems) => {
            view.problems = problems;
            Ok(false)
        }
    }
}

/// Điền phần địa chỉ cho giao diện, trả về origin khi địa chỉ đã đủ để nối.
async fn address(
    ctx: &Ctx,
    plan: &Plan,
    raw: &str,
    view: &mut AddressView,
) -> Result<Option<String>, ApiError> {
    if raw.trim().is_empty() {
        return Ok(None);
    }
    let runner = ctx.space()?.runner(&ctx.app)?;
    let listener = Arc::new(Recorder::new(ctx.clone(), None, plan));
    let filled = runner
        .fill(
            &plan.collection,
            plan.options(ctx),
            json!({ "url": raw }),
            listener,
        )
        .await;
    let filled = match filled {
        Ok(filled) => filled,
        Err(reason) => {
            view.error = Some(reason);
            return Ok(None);
        }
    };
    let url = filled.doc["url"].as_str().unwrap_or_default();
    view.variable = scheme_variable(raw, url);
    view.missing = filled.missing;
    if !view.missing.is_empty() {
        return Ok(None);
    }
    match read_address(url) {
        Ok(address) => {
            view.reading = Some(address.reading);
            Ok(Some(address.url.origin()))
        }
        Err(reason) => {
            view.error = Some(reason);
            Ok(None)
        }
    }
}

/// App chỉ tự hỏi khi người dùng để mục này bật và môi trường không được đánh dấu cẩn thận.
async fn may_ask(ctx: &Ctx, compose: &GrpcCompose) -> Result<bool, ApiError> {
    if !ctx.app.settings().grpc_reflection {
        return Ok(false);
    }
    let Some(environment) = compose.place.environment.clone() else {
        return Ok(true);
    };
    ctx.files(move |files| {
        let careful = files.get(&environment).ok().is_some_and(
            |entry| matches!(entry.doc.as_ref(), Doc::Environment(doc) if doc.careful),
        );
        Ok(!careful)
    })
    .await
}

#[derive(Debug, Default)]
struct Asked(Mutex<Option<Vec<Vec<u8>>>>);

/// Chạy reflection như một lời gọi, để địa chỉ, metadata và xác thực được lo như khi gọi thật.
#[async_trait]
impl Caller for Asked {
    fn kind(&self) -> &'static str {
        "grpc"
    }

    async fn call(&self, call: Call) -> Result<Answer, CallError> {
        let address = read_address(&call.url).map_err(CallError::NotSent)?;
        call.gate
            .check(&address.url)
            .map_err(s1post_http::HttpError::Barred)?;
        let head = build_head(
            &sendable(&call.headers),
            call.auth.as_ref(),
            &address.url,
            None,
        )
        .map_err(CallError::NotSent)?;
        let mut options = call.options.clone();
        options.server_name = call.doc["options"]["serverName"]
            .as_str()
            .filter(|name| !name.is_empty())
            .map(str::to_owned);
        options.timeout = None;
        let files = reflect(&call.client, &options, &address.url, &head.headers)
            .await
            .map_err(|error| CallError::NotSent(error.to_string()))?;
        *lock(&self.0) = Some(files);
        // Không có gì để trả ngoài các file đã cất.
        Err(CallError::NotSent(String::new()))
    }
}

/// Lỗi trong là câu cho người dùng.
async fn ask(
    ctx: &Ctx,
    plan: &Plan,
    effective: &Effective,
) -> Result<Result<Vec<Vec<u8>>, String>, ApiError> {
    let space = ctx.space()?;
    let asked = Arc::new(Asked::default());
    let runner = space.runner(&ctx.app)?;
    let mut options = plan.options(ctx);
    options.callers = vec![asked.clone()];
    let listener = Arc::new(Recorder::new(ctx.clone(), None, plan));
    let text = "App hỏi danh sách method của server này";
    let note = ConsoleBody::Log {
        level: Level::Info,
        values: vec![text.into()],
        masked: None,
    };
    let from = effective.from.as_deref().unwrap_or("grpc");
    ctx.app.console().write(ctx, from, None, note);
    runner
        .run(&plan.collection, options, listener.clone())
        .await?;
    if let Some(files) = lock(&asked.0).take() {
        return Ok(Ok(files));
    }
    let outcome = listener.answer().map(|item| item.outcome.clone());
    let reason = match outcome {
        Some(ItemOutcome::NotSent(reason)) => reason,
        Some(ItemOutcome::Failed(error)) => error.to_string(),
        _ => "không hỏi được server".to_owned(),
    };
    Ok(Err(listener.redactor().text(&reason).into_owned()))
}

#[derive(Deserialize, TS)]
#[ts(rename = "GrpcTypeParams")]
pub(super) struct TypeName {
    key: String,
    r#type: String,
}

pub(super) async fn shape(_: Ctx, params: TypeName) -> Result<Shape, ApiError> {
    let schema = source::shown(&params.key)?;
    schema
        .shape(&params.r#type)
        .ok_or_else(|| ApiError::not_found("định nghĩa không có kiểu này"))
}

pub(super) async fn sample(_: Ctx, params: TypeName) -> Result<String, ApiError> {
    let schema = source::shown(&params.key)?;
    schema
        .sample(&params.r#type)
        .ok_or_else(|| ApiError::not_found("định nghĩa không có kiểu này"))
}
