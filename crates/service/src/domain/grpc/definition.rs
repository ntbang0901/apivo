//! Methods and types of a gRPC request, from files or by asking the server.

use std::sync::Arc;

use s1post_grpc::{Problem, Schema, Service, Shape};
use s1post_grpc_call::{Hint, NEEDS_TLS, NOT_TLS, Reading, descriptor_set, read_address};
use s1post_store::Doc;
use serde::{Deserialize, Serialize};
use serde_json::json;
use ts_rs::TS;

use super::{GrpcCompose, ask::ask, source};
use crate::{
    ApiError,
    ctx::Ctx,
    domain::request::{plan::Plan, recorder::Recorder},
};

#[derive(Deserialize, TS)]
#[ts(optional_fields, rename = "GrpcDefinitionParams")]
pub(super) struct Params {
    request: GrpcCompose,
    /// Drops the stored one and reads or asks again.
    refresh: Option<bool>,
    /// Asks the server when nothing is stored.
    ask: Option<bool>,
    /// The app asks on leaving the address field; the user did not click.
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
    /// The scheme comes from this variable, so the lock button cannot change it.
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
    /// The collection or folder setting the definition.
    from: Option<String>,
    /// `None` without a definition.
    key: Option<String>,
    services: Vec<Service>,
    problems: Vec<Problem>,
    files: Vec<String>,
    #[ts(type = "number")]
    fetched_at: Option<i64>,
    /// Why there is no method list yet.
    error: Option<String>,
    hint: Option<Hint>,
}

impl View {
    fn show(&mut self, schema: &Arc<Schema>) {
        self.key = Some(source::show(schema));
        self.services = schema.services();
    }
}

/// Name of the variable starting the address when it carries the scheme.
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
    match ask(&ctx, &plan).await? {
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
            // When asking again fails, the current list is still usable.
            if refresh {
                show_kept(&ctx, &space, &origin, &mut view)?;
            }
        }
    }
    Ok(view)
}

/// Puts the stored server definition into `view`. `false` when none is stored or it cannot be read.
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

/// Fills the address part for the UI and returns the origin once the address is complete enough to
/// connect.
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

/// The app asks on its own only when the user left this on and the environment is not marked as
/// real.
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
        .ok_or_else(|| ApiError::not_found("the definition has no such type"))
}

pub(super) async fn sample(_: Ctx, params: TypeName) -> Result<String, ApiError> {
    let schema = source::shown(&params.key)?;
    schema
        .sample(&params.r#type)
        .ok_or_else(|| ApiError::not_found("the definition has no such type"))
}
