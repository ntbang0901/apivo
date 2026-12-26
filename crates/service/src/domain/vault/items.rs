//! Xem, thêm, sửa và xóa các mục trong két.

use std::collections::BTreeSet;

use icu_normalizer::ComposingNormalizerBorrowed;
use s1post_local::{NewVaultItem, VaultChange, VaultItem};
use s1post_runner::HostRule;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    ApiError,
    ctx::Ctx,
    route::{Nothing, Route},
};

const LONGEST_NAME: usize = 200;

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("vault.list", list),
        Route::new("vault.add", add),
        Route::new("vault.change", change),
        Route::new("vault.setValue", set_value),
        Route::new("vault.reveal", reveal),
        Route::new("vault.remove", remove),
        Route::new("vault.restore", restore),
        Route::new("vault.allow", allow),
    ]
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct VaultItemView {
    id: String,
    name: String,
    note: String,
    /// Trống là gửi tới máy nào cũng được.
    domains: Vec<String>,
    enabled: bool,
    has_value: bool,
    used_at: Option<i64>,
    updated_at: i64,
}

impl From<VaultItem> for VaultItemView {
    fn from(item: VaultItem) -> Self {
        Self {
            id: item.id,
            name: item.name,
            note: item.note,
            domains: item.domains,
            enabled: item.enabled,
            has_value: item.has_value,
            used_at: item.used_at,
            updated_at: item.updated_at,
        }
    }
}

/// Xem được cả khi két khóa, vì ở đây không có giá trị nào.
async fn list(ctx: Ctx, _: Nothing) -> Result<Vec<VaultItemView>, ApiError> {
    let items = ctx.db().vault_items()?.into_iter();
    Ok(items.map(VaultItemView::from).collect())
}

/// Tên như được lưu. Hai bàn phím gõ cùng một chữ có dấu có thể cho hai chuỗi byte khác nhau.
pub(super) fn name_of(text: &str) -> String {
    ComposingNormalizerBorrowed::new_nfc()
        .normalize(text.trim())
        .into_owned()
}

pub(super) fn check_name(name: &str) -> Result<(), ApiError> {
    let problem = if name.is_empty() {
        "tên không được để trống".to_owned()
    } else if name.contains(['{', '}']) || name.contains(char::is_control) {
        "tên không được có dấu ngoặc nhọn hay xuống dòng".to_owned()
    } else if name.chars().count() > LONGEST_NAME {
        format!("tên không được dài quá {LONGEST_NAME} ký tự")
    } else {
        return Ok(());
    };
    Err(ApiError::invalid(problem))
}

/// Dạng chuẩn của từng dòng. Dòng trống thì bỏ, dòng trùng thì giữ một.
pub(super) fn clean_domains(domains: &[String]) -> Result<Vec<String>, ApiError> {
    let mut seen = BTreeSet::new();
    let mut clean = vec![];
    for text in domains.iter().filter(|text| !text.trim().is_empty()) {
        let rule = HostRule::parse(text)
            .map_err(ApiError::invalid)?
            .to_string();
        if seen.insert(rule.clone()) {
            clean.push(rule);
        }
    }
    Ok(clean)
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct AddVaultItem {
    name: String,
    /// Thiếu là để trống, điền sau.
    value: Option<String>,
    note: Option<String>,
    domains: Option<Vec<String>>,
}

#[derive(Serialize, TS)]
struct AddedVaultItem {
    id: String,
}

async fn add(ctx: Ctx, params: AddVaultItem) -> Result<AddedVaultItem, ApiError> {
    let name = name_of(&params.name);
    check_name(&name)?;
    let new = NewVaultItem {
        name,
        value: params.value.filter(|value| !value.is_empty()),
        note: params.note.unwrap_or_default(),
        domains: clean_domains(&params.domains.unwrap_or_default())?,
        enabled: true,
    };
    let key = ctx.vault_key().await?;
    let id = ctx.db().add_vault_item(&key, &new)?;
    ctx.app.vault_changed();
    Ok(AddedVaultItem { id })
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct ChangeVaultItem {
    id: String,
    name: Option<String>,
    note: Option<String>,
    domains: Option<Vec<String>>,
    enabled: Option<bool>,
}

async fn change(ctx: Ctx, params: ChangeVaultItem) -> Result<(), ApiError> {
    let name = params.name.as_deref().map(name_of);
    if let Some(name) = &name {
        check_name(name)?;
    }
    let change = VaultChange {
        name,
        note: params.note,
        domains: params.domains.as_deref().map(clean_domains).transpose()?,
        enabled: params.enabled,
    };
    // Không cần khóa để ghi, nhưng nới danh sách máy lúc két khóa thì khóa cũng như không.
    ctx.vault_key().await?;
    ctx.db().change_vault_item(&params.id, &change)?;
    ctx.app.vault_changed();
    Ok(())
}

#[derive(Deserialize, TS)]
struct SetVaultValue {
    id: String,
    value: String,
}

async fn set_value(ctx: Ctx, params: SetVaultValue) -> Result<(), ApiError> {
    let key = ctx.vault_key().await?;
    let value = Some(params.value.as_str()).filter(|value| !value.is_empty());
    ctx.db().set_vault_value(&key, &params.id, value)?;
    ctx.app.vault_changed();
    Ok(())
}

#[derive(Deserialize, TS)]
struct VaultItemId {
    id: String,
}

/// Giá trị thật, khi người dùng bấm xem hay chép.
async fn reveal(ctx: Ctx, params: VaultItemId) -> Result<Option<String>, ApiError> {
    let key = ctx.vault_key().await?;
    Ok(ctx.db().vault_value(&key, &params.id)?)
}

#[derive(Deserialize, TS)]
struct VaultItemIds {
    ids: Vec<String>,
}

async fn remove(ctx: Ctx, params: VaultItemIds) -> Result<(), ApiError> {
    ctx.vault_key().await?;
    ctx.db().remove_vault_items(&params.ids)?;
    ctx.app.vault_changed();
    Ok(())
}

async fn restore(ctx: Ctx, params: VaultItemIds) -> Result<(), ApiError> {
    ctx.db().restore_vault_items(&params.ids)?;
    ctx.app.vault_changed();
    Ok(())
}

#[derive(Deserialize, TS)]
struct AllowHost {
    /// Tên mục trong két.
    name: String,
    host: String,
}

/// Thêm một máy vào danh sách được phép của một mục.
async fn allow(ctx: Ctx, params: AllowHost) -> Result<(), ApiError> {
    ctx.vault_key().await?;
    let item = ctx
        .db()
        .vault_item(&name_of(&params.name))?
        .ok_or_else(|| {
            ApiError::not_found(format!("trong két không còn mục \"{}\"", params.name))
        })?;
    // Danh sách trống đã là máy nào cũng được. Thêm một máy vào đó lại thành chỉ máy ấy.
    if item.domains.is_empty() {
        return Ok(());
    }
    let mut domains = item.domains;
    domains.push(params.host);
    let change = VaultChange {
        domains: Some(clean_domains(&domains)?),
        ..VaultChange::default()
    };
    ctx.db().change_vault_item(&item.id, &change)?;
    ctx.app.vault_changed();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_must_survive_being_written_in_a_request() {
        for name in ["Khóa Stripe", "a.b/c:d", "日本"] {
            assert!(check_name(name).is_ok(), "{name}");
        }
        for name in ["", "a}b", "{{x", "hai\ndòng", &"x".repeat(201)] {
            assert!(check_name(name).is_err(), "{name}");
        }
    }

    #[test]
    fn domains_are_saved_in_one_form() {
        let given = [
            "",
            " API.vi-du.vn ",
            "https://api.vi-du.vn/a?b",
            "*.vi-du.vn:8443",
        ];
        let given = given.map(str::to_owned);
        assert_eq!(
            clean_domains(&given).unwrap(),
            ["api.vi-du.vn", "*.vi-du.vn:8443"]
        );
        assert!(clean_domains(&["a b".to_owned()]).is_err());
    }
}
