//! Danh sách kết nối, thêm, sửa, xóa, kiểm tra và duyệt.

use std::collections::BTreeMap;

use s1post_keystore::{Config, Credentials, Settings, Status, Step, check_line, locate};
use s1post_local::{NewVaultStore, StoreSecret, VaultStore};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Desk, desk};
use crate::{
    ApiError, ErrorCode,
    ctx::Ctx,
    domain::command_line::search_path,
    route::{Nothing, Route},
};

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("keystore.list", list),
        Route::new("keystore.add", add),
        Route::new("keystore.change", change),
        Route::new("keystore.remove", remove),
        Route::new("keystore.restore", restore),
        Route::new("keystore.check", check),
        Route::new("keystore.browse", browse),
        Route::new("keystore.forget", forget),
        Route::new("keystore.tools", tools),
    ]
}

/// Dài hơn thế thì câu lỗi và bảng đều khó đọc.
const LONGEST_NAME: usize = 100;

#[derive(Serialize, TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum KeystoreState {
    Ready {
        /// Hạn của phiên, mili giây từ 1970.
        #[ts(type = "number | null")]
        until: Option<i64>,
    },
    SignedOut,
    NoCredentials,
    SigningIn,
    Failed {
        reason: String,
        #[ts(type = "number")]
        at: i64,
    },
    /// Két đang khóa nên chưa biết.
    Locked,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct KeystoreView {
    id: String,
    name: String,
    config: Config,
    remember: bool,
    /// Tên những khóa đăng nhập đã điền. Giá trị của chúng không bao giờ rời phía Rust.
    filled: Vec<String>,
    state: KeystoreState,
    /// Cách đăng nhập, khi có gì để đăng nhập.
    step: Option<Step>,
    /// Đang giữ một phiên đăng nhập, nên đăng xuất được.
    signed_in: bool,
    /// Số mục trong két lấy từ kho này.
    items: u32,
}

async fn list(ctx: Ctx, _: Nothing) -> Result<Vec<KeystoreView>, ApiError> {
    let rows = ctx.db().vault_stores()?;
    if rows.is_empty() {
        return Ok(vec![]);
    }
    let key = ctx.app.vault_key().await?;
    let items = ctx.db().vault_items()?;
    let keeper = ctx.app.keeper()?;
    ctx.blocking(move |ctx| {
        let mut all = vec![];
        for row in rows {
            let Settings { remember, config } = desk::saved(&row)?;
            let used = items
                .iter()
                .filter(|item| item.link.as_ref().is_some_and(|link| link.store == row.id))
                .count();
            let mut view = KeystoreView {
                id: row.id.clone(),
                name: row.name.clone(),
                config,
                remember,
                filled: vec![],
                state: KeystoreState::Locked,
                step: None,
                signed_in: false,
                items: u32::try_from(used).unwrap_or(u32::MAX),
            };
            if let Some(key) = &key {
                let store = desk::store(&ctx.app, key, &row)?;
                let desk = Desk::new(ctx, key.clone());
                view.filled = store.credentials.0.keys().cloned().collect();
                view.step = keeper.step(&store);
                view.signed_in = ctx
                    .db()
                    .store_secret(key, &row.id, StoreSecret::Session)?
                    .is_some();
                let stores = ctx.app.keystores();
                view.state = if stores.flows.is_running(&row.id) {
                    KeystoreState::SigningIn
                } else if let Some((reason, at)) = stores.failure(&row.id) {
                    KeystoreState::Failed { reason, at }
                } else {
                    match keeper.status(&store, &desk) {
                        Status::Ready { until } => KeystoreState::Ready { until },
                        Status::SignedOut => KeystoreState::SignedOut,
                        Status::NoCredentials => KeystoreState::NoCredentials,
                    }
                };
            }
            all.push(view);
        }
        Ok(all)
    })
    .await
}

fn check_name(name: &str) -> Result<(), ApiError> {
    if name.is_empty() {
        return Err(ApiError::invalid("chưa đặt tên cho kho"));
    }
    // Câu lỗi để tên trong dấu nháy kép, giao diện tìm tên theo đó.
    if name.contains('"') || name.chars().any(char::is_control) {
        return Err(ApiError::invalid(
            "tên kho không được có dấu \" hay xuống dòng",
        ));
    }
    if name.chars().count() > LONGEST_NAME {
        return Err(ApiError::invalid(format!(
            "tên kho dài nhất {LONGEST_NAME} ký tự"
        )));
    }
    Ok(())
}

fn check_config(ctx: &Ctx, config: &Config) -> Result<(), ApiError> {
    if config.runs_programs() && matches!(ctx.app.shell(), crate::Shell::Off) {
        return Err(ApiError::refused(
            "bản này không được chạy chương trình trên máy nên không dùng được loại kho này",
        ));
    }
    let missing = match config {
        Config::HashiCorp(vault) => vault.address.trim().is_empty().then_some("địa chỉ"),
        Config::Command(command) => command.line.trim().is_empty().then_some("dòng lệnh"),
        Config::Aws(_) | Config::OnePassword(_) => None,
    };
    if let Some(what) = missing {
        return Err(ApiError::invalid(format!("chưa điền {what} của kho")));
    }
    if let Config::Command(command) = config {
        check_line(&command.line).map_err(|trouble| ApiError::invalid(trouble.message))?;
    }
    Ok(())
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct AddKeystore {
    name: String,
    config: Config,
    credentials: Option<BTreeMap<String, String>>,
    remember: Option<bool>,
}

#[derive(Serialize, TS)]
struct AddedKeystore {
    id: String,
}

fn sealed(credentials: &Credentials) -> Result<Option<String>, ApiError> {
    Ok(match credentials.0.is_empty() {
        true => None,
        false => Some(serde_json::to_string(credentials)?),
    })
}

async fn add(ctx: Ctx, params: AddKeystore) -> Result<AddedKeystore, ApiError> {
    let name = params.name.trim().to_owned();
    check_name(&name)?;
    check_config(&ctx, &params.config)?;
    let mut credentials = Credentials(params.credentials.unwrap_or_default());
    credentials.0.retain(|_, value| !value.is_empty());
    let key = ctx.vault_key().await?;
    let kind = params.config.kind().name().to_owned();
    let saved = Settings {
        remember: params.remember.unwrap_or(true),
        config: params.config,
    };
    let new = NewVaultStore {
        name,
        kind,
        config: serde_json::to_string(&saved)?,
    };
    let id = ctx.db().add_vault_store(&new)?;
    if let Some(text) = sealed(&credentials)? {
        ctx.db()
            .set_store_secret(&key, &id, StoreSecret::Credentials, Some(&text))?;
    }
    ctx.app.vault_changed();
    Ok(AddedKeystore { id })
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct ChangeKeystore {
    id: String,
    name: Option<String>,
    config: Option<Config>,
    /// Chỉ những khóa được thay. Chữ trống là bỏ khóa đó.
    credentials: Option<BTreeMap<String, String>>,
    remember: Option<bool>,
}

#[derive(Serialize, TS)]
struct ChangedKeystore {
    /// Khóa đăng nhập cũ đã bị bỏ vì kết nối trỏ sang nơi khác.
    cleared: bool,
}

async fn change(ctx: Ctx, params: ChangeKeystore) -> Result<ChangedKeystore, ApiError> {
    let key = ctx.vault_key().await?;
    let row = found(&ctx, &params.id)?;
    let old = desk::store(&ctx.app, &key, &row)?;
    let name = params.name.map(|name| name.trim().to_owned());
    if let Some(name) = &name {
        check_name(name)?;
    }
    let config = params.config.unwrap_or_else(|| old.config.clone());
    if config.kind() != old.config.kind() {
        return Err(ApiError::invalid(
            "không đổi được loại kho. Hãy nối một kho mới",
        ));
    }
    check_config(&ctx, &config)?;
    // Không gửi khóa cũ sang một máy chủ khác.
    let moved = config.destination() != old.config.destination();
    let mut credentials = match moved {
        true => Credentials::default(),
        false => old.credentials.clone(),
    };
    let typed = params.credentials.unwrap_or_default();
    let is_new_secret = !typed.is_empty();
    for (name, value) in typed {
        match value.is_empty() {
            true => credentials.0.remove(&name),
            false => credentials.0.insert(name, value),
        };
    }
    let cleared = moved && !old.credentials.0.is_empty();
    let saved = Settings {
        remember: params.remember.unwrap_or(old.remember),
        config,
    };
    let is_new_login =
        is_new_secret || saved.config != old.config || saved.remember != old.remember;
    ctx.db().change_vault_store(
        &row.id,
        name.as_deref(),
        Some(&serde_json::to_string(&saved)?),
    )?;
    ctx.db().set_store_secret(
        &key,
        &row.id,
        StoreSecret::Credentials,
        sealed(&credentials)?.as_deref(),
    )?;
    let stores = ctx.app.keystores();
    stores.note(&row.id, None);
    if is_new_login {
        stores.flows.stop(&row.id);
        ctx.app
            .keeper()?
            .sign_out(&old, &Desk::new(&ctx, key.clone()));
    } else {
        stores.forget(Some(&row.id));
    }
    ctx.app.vault_changed();
    Ok(ChangedKeystore { cleared })
}

fn found(ctx: &Ctx, id: &str) -> Result<VaultStore, ApiError> {
    ctx.db()
        .vault_store(id)?
        .ok_or_else(|| ApiError::new(ErrorCode::NotFound, "kho này đã bị xóa"))
}

#[derive(Deserialize, TS)]
pub(super) struct KeystoreId {
    pub id: String,
}

async fn remove(ctx: Ctx, params: KeystoreId) -> Result<(), ApiError> {
    ctx.vault_key().await?;
    ctx.db().remove_vault_store(&params.id)?;
    let stores = ctx.app.keystores();
    stores.flows.stop(&params.id);
    stores.forget(Some(&params.id));
    stores.note(&params.id, None);
    ctx.app.vault_changed();
    Ok(())
}

async fn restore(ctx: Ctx, params: KeystoreId) -> Result<(), ApiError> {
    ctx.db().restore_vault_store(&params.id)?;
    ctx.app.vault_changed();
    Ok(())
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct KeystoreReach {
    signed_in: bool,
    detail: String,
}

async fn check(ctx: Ctx, params: KeystoreId) -> Result<KeystoreReach, ApiError> {
    let key = ctx.vault_key().await?;
    let store = desk::open_store(&ctx.app, &key, &params.id)?;
    let desk = Desk::new(&ctx, key);
    let reach = ctx.app.keeper()?.check(&store, &desk).await;
    let stores = ctx.app.keystores();
    stores.note(
        &store.id,
        reach.as_ref().err().map(|trouble| &*trouble.message),
    );
    ctx.app.vault_changed();
    let reach = reach.map_err(|trouble| super::signin::failed(&store.id, trouble))?;
    Ok(KeystoreReach {
        signed_in: reach.signed_in,
        detail: reach.detail,
    })
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct BrowseKeystore {
    id: String,
    /// Chỗ đang xem, trống là gốc.
    at: String,
    after: Option<String>,
    query: Option<String>,
}

#[derive(Serialize, TS)]
struct KeystoreEntry {
    name: String,
    place: String,
    folder: bool,
    /// Tên mục trong két đã lấy từ đúng chỗ này.
    linked: Option<String>,
}

#[derive(Serialize, TS)]
struct KeystorePage {
    entries: Vec<KeystoreEntry>,
    next: Option<String>,
}

async fn browse(ctx: Ctx, params: BrowseKeystore) -> Result<KeystorePage, ApiError> {
    let key = ctx.vault_key().await?;
    let store = desk::open_store(&ctx.app, &key, &params.id)?;
    let desk = Desk::new(&ctx, key);
    let query = params.query.unwrap_or_default();
    let page = ctx
        .app
        .keeper()?
        .browse(&store, &params.at, params.after.as_deref(), &query, &desk)
        .await
        .map_err(|trouble| super::signin::failed(&store.id, trouble))?;
    let items = ctx.db().vault_items()?;
    let linked = |place: &str| {
        items
            .iter()
            .find(|item| {
                item.link
                    .as_ref()
                    .is_some_and(|link| link.store == store.id && link.place == place)
            })
            .map(|item| item.name.clone())
    };
    Ok(KeystorePage {
        entries: page
            .entries
            .into_iter()
            .map(|entry| KeystoreEntry {
                linked: linked(&entry.place),
                name: entry.name,
                place: entry.place,
                folder: entry.folder,
            })
            .collect(),
        next: page.next,
    })
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct ForgetValues {
    /// Thiếu là mọi kho.
    id: Option<String>,
}

/// Bỏ giá trị đang giữ, lần sau lấy lại.
async fn forget(ctx: Ctx, params: ForgetValues) -> Result<(), ApiError> {
    let stores = ctx.app.keystores();
    stores.forget(params.id.as_deref());
    if let Some(id) = &params.id {
        stores.note(id, None);
    }
    ctx.app.vault_changed();
    Ok(())
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct KeystoreTools {
    /// Những chương trình tìm thấy trên máy.
    found: Vec<String>,
    /// Có `~/.vault-token` của lệnh `vault`.
    vault_token_file: bool,
    aws_profiles: Vec<KeystoreAwsProfile>,
    /// `false` khi bản này không được chạy chương trình.
    programs: bool,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct KeystoreAwsProfile {
    name: String,
    needs_login: bool,
    problem: Option<String>,
}

const TOOLS: [&str; 6] = ["op", "security", "pass", "doppler", "infisical", "bws"];

async fn tools(ctx: Ctx, _: Nothing) -> Result<KeystoreTools, ApiError> {
    ctx.blocking(|ctx| {
        let programs = !matches!(ctx.app.shell(), crate::Shell::Off);
        let path = match programs {
            true => search_path(ctx.app.shell()),
            false => vec![],
        };
        let found = TOOLS.iter().filter(|name| locate(name, &path).is_some());
        let token = ctx.app.home().map(|(home, _)| home.join(".vault-token"));
        let profiles = ctx
            .app
            .aws()
            .and_then(|dir| s1post_auth::list_aws_profiles(&dir).ok())
            .unwrap_or_default();
        Ok(KeystoreTools {
            found: found.map(|name| (*name).to_owned()).collect(),
            vault_token_file: token.is_some_and(|file| file.is_file()),
            aws_profiles: profiles
                .into_iter()
                .map(|one| KeystoreAwsProfile {
                    name: one.name,
                    needs_login: one.needs_login,
                    problem: one.problem,
                })
                .collect(),
            programs,
        })
    })
    .await
}
