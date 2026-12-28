//! Biến: giá trị nào đang được dùng, đến từ đâu, và sửa giá trị riêng của máy này.

use s1post_core::Variable;
use s1post_dynamic::expression::FUNCTIONS;
use s1post_runner::VAULT_PREFIX;
use s1post_store::{CollectionDoc, Doc, EnvironmentDoc, Kind, StoreError, VariableDoc, Workspace};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::{
    ApiError, AppEvent,
    ctx::Ctx,
    domain::dataset::dataset_names,
    route::{Nothing, Route},
    values::Layer,
};

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("variables.visible", visible),
        Route::new("variables.local", local),
        Route::new("variables.set", set),
        Route::new("variables.setAll", set_all),
        Route::new("variables.keep", keep),
        Route::new("variables.forget", forget),
        Route::new("variables.forgetAll", forget_all),
        Route::new("variables.reveal", reveal),
        Route::new("variables.dynamic", dynamic),
        Route::new("variables.functions", functions),
    ]
}

/// Biến có sẵn, mỗi lần dùng là một giá trị mới, ví dụ `$guid`.
#[derive(Clone, Copy, Debug, Serialize, TS)]
struct DynamicVariable {
    name: &'static str,
    about: &'static str,
}

async fn dynamic(_: Ctx, _: Nothing) -> Result<Vec<DynamicVariable>, ApiError> {
    let known = s1post_dynamic::all().iter();
    Ok(known
        .map(|one| DynamicVariable {
            name: one.name,
            about: one.about,
        })
        .collect())
}

/// Hàm dùng sau dấu `|` trong `{{tên | base64}}`.
#[derive(Clone, Copy, Debug, Serialize, TS)]
struct VariableFunction {
    name: &'static str,
    /// Những gì viết trong ngoặc, trống khi không nhận gì. Phần có dấu `?` ở cuối không bắt buộc.
    args: &'static str,
    about: &'static str,
}

async fn functions(_: Ctx, _: Nothing) -> Result<Vec<VariableFunction>, ApiError> {
    let known = FUNCTIONS.iter();
    Ok(known
        .map(|one| VariableFunction {
            name: one.name,
            args: one.args,
            about: one.about,
        })
        .collect())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
enum Origin {
    Environment,
    Collection,
    Globals,
    /// Mục trong két, dùng bằng `{{vault:tên}}`.
    Vault,
    /// Tên dataset, nguồn hay view, ra ID của nó.
    Dataset,
}

/// Một biến dùng được ở chỗ đang soạn.
#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct VisibleVariable {
    name: String,
    /// `null` khi là biến bí mật.
    value: Option<Value>,
    secret: bool,
    origin: Origin,
    /// Scope chứa biến, và tên để hiện cho người dùng.
    scope: String,
    scope_name: String,
    /// Tên mục trong két mà biến bí mật này lấy giá trị từ đó.
    from_vault: Option<String>,
    /// Có biến cùng tên ở nơi được ưu tiên hơn, nên biến này không được dùng.
    shadowed: bool,
    /// Chưa có giá trị trên máy này, ví dụ biến bí mật của một workspace vừa tải về.
    empty: bool,
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct VisibleParams {
    /// Request, folder hoặc collection đang soạn.
    item: Option<String>,
    environment: Option<String>,
}

/// Mọi biến dùng được, nơi được ưu tiên hơn đứng trước.
async fn visible(ctx: Ctx, params: VisibleParams) -> Result<Vec<VisibleVariable>, ApiError> {
    let layers = ctx
        .files(move |files| {
            let mut layers = vec![];
            if let Some(id) = &params.environment {
                let chain = Layer::environments(files, id);
                layers.extend(
                    chain
                        .into_iter()
                        .rev()
                        .map(|layer| (Origin::Environment, layer)),
                );
            }
            let collection = params.item.as_deref().and_then(|id| {
                let line = files.lineage(id);
                line.last().map(|entry| entry.id.clone())
            });
            if let Some(layer) = collection.and_then(|id| Layer::read(files, &id)) {
                layers.push((Origin::Collection, layer));
            }
            layers.push((Origin::Globals, Layer::globals(files)));
            Ok(layers)
        })
        .await?;
    let mut found: Vec<VisibleVariable> = vec![];
    for (origin, layer) in layers {
        let merged = ctx.merge(&layer)?;
        let mut here: Vec<VisibleVariable> = vec![];
        // Trong một nơi, biến cùng tên đứng sau thắng.
        for variable in merged.scope.values.into_iter().rev() {
            if variable.disabled {
                continue;
            }
            let taken = |list: &[VisibleVariable]| list.iter().any(|it| it.name == variable.key);
            let shadowed = taken(&found) || taken(&here);
            here.push(show(variable, origin, &layer, shadowed));
        }
        here.reverse();
        found.extend(here);
    }
    let items = ctx.db().vault_items()?.into_iter();
    let usable = items.filter(|item| item.enabled && item.has_value);
    found.extend(usable.map(|item| VisibleVariable {
        name: format!("{VAULT_PREFIX}{}", item.name),
        value: None,
        secret: true,
        origin: Origin::Vault,
        scope: "vault".into(),
        scope_name: String::new(),
        from_vault: None,
        shadowed: false,
        empty: false,
    }));
    for one in dataset_names(&ctx) {
        let shadowed = found.iter().any(|variable| variable.name == one.name);
        found.push(VisibleVariable {
            name: one.name,
            value: Some(one.id.into()),
            secret: false,
            origin: Origin::Dataset,
            scope: one.dataset_id,
            scope_name: one.dataset,
            from_vault: None,
            shadowed,
            empty: false,
        });
    }
    Ok(found)
}

fn show(variable: Variable, origin: Origin, layer: &Layer, shadowed: bool) -> VisibleVariable {
    let secret = variable.kind.as_deref() == Some("secret");
    let pointer = VariableDoc::new("", variable.value.clone());
    VisibleVariable {
        name: variable.key,
        empty: matches!(&variable.value, Value::Null) || variable.value == "",
        value: (!secret).then_some(variable.value),
        from_vault: pointer.vault_item().filter(|_| secret).map(str::to_owned),
        secret,
        origin,
        scope: layer.id.clone(),
        scope_name: layer.name.clone(),
        shadowed,
    }
}

#[derive(Deserialize, TS)]
struct ScopeId {
    scope: String,
}

/// Giá trị riêng của máy này cho một biến.
#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct LocalValue {
    name: String,
    /// `null` khi là bí mật, hoặc khi script đã xóa biến.
    value: Option<Value>,
    secret: bool,
    removed: bool,
}

async fn local(ctx: Ctx, params: ScopeId) -> Result<Vec<LocalValue>, ApiError> {
    let space = ctx.space()?;
    let plain = ctx.db().local_values(&space.id, &params.scope)?;
    let secrets = ctx.db().secrets(&ctx.secret_owner(&params.scope)?)?;
    let plain = plain.into_iter().map(|(name, value)| LocalValue {
        name,
        removed: value.is_none(),
        value,
        secret: false,
    });
    let secrets = secrets.into_iter().map(|row| LocalValue {
        name: row.name,
        value: None,
        secret: true,
        removed: false,
    });
    Ok(plain.chain(secrets).collect())
}

#[derive(Deserialize, TS)]
struct SetValue {
    scope: String,
    name: String,
    value: Value,
    secret: bool,
}

async fn holds_variables(ctx: &Ctx, scope: &str) -> Result<(), ApiError> {
    let scope = scope.to_owned();
    ctx.files(move |files| match files.get(&scope)?.kind {
        Kind::Environment | Kind::Collection => Ok(()),
        Kind::Folder
        | Kind::Request
        | Kind::Dataset
        | Kind::WebSocket
        | Kind::Grpc
        | Kind::Mock => Err(no_variables()),
    })
    .await
}

async fn set(ctx: Ctx, params: SetValue) -> Result<(), ApiError> {
    holds_variables(&ctx, &params.scope).await?;
    if params.secret {
        // Biến vừa đổi thành bí mật thì không để lại bản chữ thường.
        ctx.db()
            .forget_local_value(&ctx.space()?.id, &params.scope, &params.name)?;
    }
    ctx.set_value(&params.scope, &params.name, &params.value, params.secret)?;
    ctx.emit(AppEvent::ValuesChanged {
        scopes: vec![params.scope],
    });
    Ok(())
}

/// Giá trị riêng của một biến không bí mật.
#[derive(Deserialize, TS)]
struct OwnValue {
    name: String,
    value: Value,
    /// Trạng thái "script đã xóa biến"; `value` khi đó không được dùng.
    removed: bool,
}

#[derive(Deserialize, TS)]
struct SetValues {
    scope: String,
    values: Vec<OwnValue>,
}

/// Đặt nhiều giá trị mà chỉ báo một lần, vì mỗi lần báo là mọi bảng biến đọc lại từ đầu.
async fn set_all(ctx: Ctx, params: SetValues) -> Result<(), ApiError> {
    holds_variables(&ctx, &params.scope).await?;
    let workspace = &ctx.space()?.id;
    for one in &params.values {
        let value = Some(&one.value).filter(|_| !one.removed);
        ctx.db()
            .set_local_value(workspace, &params.scope, &one.name, value)?;
    }
    ctx.emit(AppEvent::ValuesChanged {
        scopes: vec![params.scope],
    });
    Ok(())
}

/// Như `variables.set`, và khai biến trong file khi thiếu dòng đó thì `{{tên}}` chưa dùng được. Biến
/// đang là bí mật thì vẫn là bí mật.
async fn keep(ctx: Ctx, mut params: SetValue) -> Result<(), ApiError> {
    let (scope, name) = (params.scope.clone(), params.name.clone());
    let declared = ctx
        .files(move |files| Ok(variables_of(files, &scope)?.1))
        .await?;
    let old = place_of(&declared, &name).map(|place| &declared[place]);
    params.secret |= old.is_some_and(|variable| variable.secret);
    let secret = params.secret;
    let scope = params.scope.clone();
    let is_ready = match old {
        Some(old) => old.enabled && old.secret == secret,
        // Giá trị riêng của máy này thì không cần có tên trong file.
        None => !secret,
    };
    // Cất xong giá trị rồi mới sửa file, vì file có thể đang giữ bản duy nhất của giá trị cũ.
    set(ctx.clone(), params).await?;
    if is_ready {
        return Ok(());
    }
    ctx.files(move |files| {
        let (mut doc, mut list) = variables_of(files, &scope)?;
        let place = place_of(&list, &name).unwrap_or_else(|| {
            list.push(VariableDoc {
                name,
                ..VariableDoc::default()
            });
            list.len() - 1
        });
        let variable = &mut list[place];
        variable.enabled = true;
        variable.secret = secret;
        if secret {
            variable.value = None;
        }
        if let Doc::Environment(EnvironmentDoc { variables, .. })
        | Doc::Collection(CollectionDoc { variables, .. }) = &mut doc
        {
            *variables = list;
        }
        files.save(&scope, doc, None)?;
        Ok(())
    })
    .await
}

fn variables_of(files: &Workspace, scope: &str) -> Result<(Doc, Vec<VariableDoc>), StoreError> {
    let doc = files.get(scope)?.doc.as_ref().clone();
    let variables = match &doc {
        Doc::Environment(doc) => doc.variables.clone(),
        Doc::Collection(doc) => doc.variables.clone(),
        Doc::Folder(_)
        | Doc::Request(_)
        | Doc::Dataset(_)
        | Doc::WebSocket(_)
        | Doc::Grpc(_)
        | Doc::Mock(_) => {
            return Err(no_variables());
        }
    };
    Ok((doc, variables))
}

fn no_variables() -> StoreError {
    StoreError::Refused("this item has no variables".into())
}

/// Dòng đang có hiệu lực trong các dòng cùng tên, tức dòng cuối cùng không bị tắt.
fn place_of(list: &[VariableDoc], name: &str) -> Option<usize> {
    let last = |accepts: fn(&VariableDoc) -> bool| {
        list.iter()
            .rposition(|variable| variable.name == name && accepts(variable))
    };
    last(|variable| variable.enabled).or_else(|| last(|_| true))
}

#[derive(Deserialize, TS)]
struct VariableName {
    scope: String,
    name: String,
}

/// Bỏ giá trị riêng để dùng lại giá trị chung trong file.
async fn forget(ctx: Ctx, params: VariableName) -> Result<(), ApiError> {
    let names = vec![params.name];
    let scope = params.scope;
    forget_all(ctx, VariableNames { scope, names }).await
}

#[derive(Deserialize, TS)]
struct VariableNames {
    scope: String,
    names: Vec<String>,
}

async fn forget_all(ctx: Ctx, params: VariableNames) -> Result<(), ApiError> {
    let owner = ctx.secret_owner(&params.scope)?;
    for name in &params.names {
        ctx.db()
            .forget_local_value(&ctx.space()?.id, &params.scope, name)?;
        ctx.db().remove_secret(&owner, name)?;
    }
    ctx.emit(AppEvent::ValuesChanged {
        scopes: vec![params.scope],
    });
    Ok(())
}

/// Giá trị thật của một biến bí mật, khi người dùng bấm xem. `null` khi chưa đặt giá trị.
async fn reveal(ctx: Ctx, params: VariableName) -> Result<Option<String>, ApiError> {
    let owner = ctx.secret_owner(&params.scope)?;
    let saved = ctx.db().secrets(&owner)?;
    if !saved.iter().any(|row| row.name == params.name) {
        return Ok(None);
    }
    Ok(ctx.db().secret(ctx.app.key()?, &owner, &params.name)?)
}
