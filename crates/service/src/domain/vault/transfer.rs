//! Mang két sang máy khác bằng file.

mod foreign;

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

use s1post_local::{DbError, NewVaultItem, VaultChange, open_with, seal_with, vault_name};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use ts_rs::TS;

use super::items::{check_name, clean_domains};
use crate::{ApiError, ctx::Ctx, route::Route};

const FORMAT: &str = "s1post-vault";
const VERSION: u64 = 1;
const PLACE: &str = "vault/export";
const LARGEST: u64 = 20 * 1024 * 1024;

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("vault.export", export),
        Route::new("vault.readImport", read_import),
        Route::new("vault.import", import),
    ]
}

/// Một mục trong file.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Carried {
    name: String,
    value: Option<String>,
    note: String,
    domains: Vec<String>,
    enabled: bool,
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct ExportVault {
    path: PathBuf,
    /// Thiếu là ghi ra file đọc được, chỉ khi `plain`.
    password: Option<String>,
    plain: Option<bool>,
    /// Thiếu là mọi mục.
    ids: Option<Vec<String>>,
}

#[derive(Serialize, TS)]
struct ExportedVault {
    count: usize,
    /// Số mục lấy từ kho ngoài nên không nằm trong file.
    linked: usize,
}

async fn export(ctx: Ctx, params: ExportVault) -> Result<ExportedVault, ApiError> {
    let password = params.password.filter(|password| !password.is_empty());
    if password.is_none() && params.plain != Some(true) {
        return Err(ApiError::invalid("cần mật khẩu cho file xuất ra"));
    }
    let key = ctx.vault_key().await?;
    let app = ctx.app.clone();
    tokio::task::spawn_blocking(move || {
        let mut items = vec![];
        let mut linked = 0;
        for item in app.db().vault_items()? {
            if params
                .ids
                .as_ref()
                .is_some_and(|ids| !ids.contains(&item.id))
            {
                continue;
            }
            if item.link.is_some() {
                linked += 1;
                continue;
            }
            items.push(Carried {
                value: app.db().vault_value(&key, &item.id)?,
                name: item.name,
                note: item.note,
                domains: item.domains,
                enabled: item.enabled,
            });
        }
        let count = items.len();
        let mut whole = json!({ "format": FORMAT, "version": VERSION });
        match password {
            Some(password) => {
                let text = serde_json::to_string(&items)?;
                whole["sealed"] = seal_with(&password, PLACE, &text)?;
            }
            None => whole["items"] = serde_json::to_value(items)?,
        }
        write_private(
            &params.path,
            &(serde_json::to_string_pretty(&whole)? + "\n"),
        )?;
        Ok(ExportedVault { count, linked })
    })
    .await?
}

/// Ghi trọn vẹn hoặc không ghi gì, và chỉ chủ máy đọc được.
pub(super) fn write_private(path: &Path, text: &str) -> Result<(), ApiError> {
    let failed = |error: std::io::Error| {
        ApiError::refused(format!("không ghi được {}: {error}", path.display()))
    };
    let dir = path.parent().filter(|dir| !dir.as_os_str().is_empty());
    // File tạm của thư viện này chỉ chủ của nó đọc được, và giữ quyền đó sau khi đổi tên.
    let mut draft =
        tempfile::NamedTempFile::new_in(dir.unwrap_or(Path::new("."))).map_err(failed)?;
    draft.write_all(text.as_bytes()).map_err(failed)?;
    draft.as_file().sync_all().map_err(failed)?;
    draft.persist(path).map_err(|error| failed(error.error))?;
    Ok(())
}

#[derive(Clone, Deserialize, TS)]
#[ts(optional_fields)]
struct ReadVaultFile {
    path: PathBuf,
    password: Option<String>,
}

#[derive(Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct VaultImport {
    /// File đã mã hóa, phải có mật khẩu mới xem được bên trong.
    needs_password: bool,
    items: Vec<ImportedSecret>,
    /// Những dòng không nhận được, kèm lý do.
    skipped: Vec<SkippedSecret>,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct ImportedSecret {
    name: String,
    has_value: bool,
    domains: Vec<String>,
    /// Trong két đã có mục cùng tên.
    taken: bool,
}

#[derive(Clone, Serialize, TS)]
struct SkippedSecret {
    name: String,
    reason: String,
}

struct Found {
    items: Vec<Carried>,
    skipped: Vec<SkippedSecret>,
}

/// Xem trước, chưa nhập gì.
async fn read_import(ctx: Ctx, params: ReadVaultFile) -> Result<VaultImport, ApiError> {
    let Some(found) = tokio::task::spawn_blocking(move || read(&params)).await?? else {
        return Ok(VaultImport {
            needs_password: true,
            ..VaultImport::default()
        });
    };
    let saved = ctx.db().vault_items()?;
    let taken: BTreeSet<&str> = saved.iter().map(|item| item.name.as_str()).collect();
    let items = found.items.into_iter().map(|item| ImportedSecret {
        taken: taken.contains(item.name.as_str()),
        has_value: item.value.is_some(),
        domains: item.domains,
        name: item.name,
    });
    Ok(VaultImport {
        needs_password: false,
        items: items.collect(),
        skipped: found.skipped,
    })
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
enum OnTaken {
    /// Giữ mục đang có trong két.
    Keep,
    /// Lấy mọi thứ từ file.
    Replace,
}

#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
struct ImportVault {
    path: PathBuf,
    password: Option<String>,
    on_taken: OnTaken,
}

#[derive(Default, Serialize, TS)]
struct VaultImported {
    added: usize,
    replaced: usize,
    kept: usize,
}

async fn import(ctx: Ctx, params: ImportVault) -> Result<VaultImported, ApiError> {
    let key = ctx.vault_key().await?;
    let app = ctx.app.clone();
    let done = tokio::task::spawn_blocking(move || {
        let from = ReadVaultFile {
            path: params.path,
            password: params.password,
        };
        let found = read(&from)?
            .ok_or_else(|| ApiError::invalid("file này đã mã hóa, cần mật khẩu để mở"))?;
        let db = app.db();
        let mut done = VaultImported::default();
        for item in found.items {
            match db.vault_item(&item.name)? {
                Some(_) if params.on_taken == OnTaken::Keep => done.kept += 1,
                Some(old) => {
                    // Hẹp danh sách máy trước rồi mới đổi giá trị: hỏng giữa chừng thì giá trị mới cũng
                    // chưa đi đâu được.
                    let change = VaultChange {
                        name: None,
                        note: Some(item.note),
                        domains: Some(item.domains),
                        enabled: Some(item.enabled),
                    };
                    db.change_vault_item(&old.id, &change)?;
                    db.set_vault_value(&key, &old.id, item.value.as_deref())?;
                    done.replaced += 1;
                }
                None => {
                    let new = NewVaultItem {
                        name: item.name,
                        value: item.value,
                        note: item.note,
                        domains: item.domains,
                        enabled: item.enabled,
                        link: None,
                    };
                    db.add_vault_item(&key, &new)?;
                    done.added += 1;
                }
            }
        }
        Ok::<_, ApiError>(done)
    })
    .await??;
    ctx.app.vault_changed();
    Ok(done)
}

/// `None` khi còn thiếu mật khẩu.
fn read(from: &ReadVaultFile) -> Result<Option<Found>, ApiError> {
    let whole = parse(&from.path)?;
    if whole["format"] != FORMAT {
        return foreign::read(&whole).map(clean).map(Some);
    }
    if whole["version"]
        .as_u64()
        .is_none_or(|version| version > VERSION)
    {
        return Err(DbError::Newer.into());
    }
    let items = match whole.get("sealed") {
        None => whole["items"].clone(),
        Some(sealed) => {
            let Some(password) = from.password.as_ref().filter(|text| !text.is_empty()) else {
                return Ok(None);
            };
            let text = open_with(password, PLACE, sealed).map_err(|error| match error {
                DbError::Newer => error.into(),
                _ => ApiError::refused("mật khẩu không đúng, hoặc file đã bị sửa"),
            })?;
            serde_json::from_str(&text)?
        }
    };
    let items: Vec<Carried> = serde_json::from_value(items)
        .map_err(|_| ApiError::refused("file két này bị hỏng nên không đọc được"))?;
    Ok(Some(clean(items)))
}

fn parse(path: &Path) -> Result<Value, ApiError> {
    let failed = |error: std::io::Error| {
        ApiError::refused(format!("không đọc được {}: {error}", path.display()))
    };
    let mut text = vec![];
    let file = fs::File::open(path).map_err(failed)?;
    file.take(LARGEST + 1)
        .read_to_end(&mut text)
        .map_err(failed)?;
    if text.len() as u64 > LARGEST {
        return Err(ApiError::refused("file này quá lớn, không phải file két"));
    }
    let text = text.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&text);
    serde_json::from_slice(text)
        .map_err(|_| ApiError::refused("file này không phải JSON, hoặc đã bị hỏng"))
}

/// Bỏ những dòng két không chứa được. Trùng tên trong cùng file thì dòng sau thắng.
fn clean(items: Vec<Carried>) -> Found {
    let mut skipped = vec![];
    let mut found: BTreeMap<String, Carried> = BTreeMap::new();
    for mut item in items {
        item.name = vault_name(&item.name);
        let domains = check_name(&item.name).and_then(|()| clean_domains(&item.domains));
        match domains {
            Ok(domains) => item.domains = domains,
            Err(error) => {
                skipped.push(SkippedSecret {
                    name: item.name,
                    reason: error.message,
                });
                continue;
            }
        }
        item.value = item.value.filter(|value| !value.is_empty());
        if let Some(old) = found.insert(item.name.clone(), item) {
            skipped.push(SkippedSecret {
                name: old.name,
                reason: "có mục khác cùng tên ở sau trong file".into(),
            });
        }
    }
    Found {
        items: found.into_values().collect(),
        skipped,
    }
}
