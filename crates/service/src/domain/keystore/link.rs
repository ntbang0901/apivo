//! Cho một mục trong két lấy giá trị từ kho ngoài.

use std::time::Duration;

use s1post_keystore::{Place, Store, Trouble, TroubleKind};
use s1post_local::{NewVaultItem, VaultChange, VaultLink, now, vault_name};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Desk, SIGN_IN_NEEDED, desk, signin::failed};
use crate::{
    ApiError,
    ctx::Ctx,
    domain::{
        monitor,
        vault::{VaultItemView, check_name, clean_domains},
    },
    route::Route,
};

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("vault.link", link),
        Route::new("vault.linkMany", link_many),
        Route::new("vault.tryPlace", try_place),
    ]
}

/// Một lượt thêm hàng loạt nhiều nhất chừng này mục.
const MOST: usize = 500;

/// Chỗ đã đọc được, viết đúng dạng.
fn read(store: &Store, text: &str) -> Result<Place, ApiError> {
    Place::read(store.config.kind(), text).map_err(ApiError::invalid)
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct LinkVaultItem {
    /// Thiếu là thêm mục mới.
    id: Option<String>,
    name: String,
    store: String,
    place: String,
    domains: Option<Vec<String>>,
    note: Option<String>,
}

#[derive(Serialize, TS)]
struct LinkedVaultItem {
    id: String,
}

async fn link(ctx: Ctx, params: LinkVaultItem) -> Result<LinkedVaultItem, ApiError> {
    let name = vault_name(&params.name);
    check_name(&name)?;
    let domains = params.domains.as_deref().map(clean_domains).transpose()?;
    let key = ctx.vault_key().await?;
    let store = desk::open_store(&ctx.app, &key, &params.store)?;
    let mut place = read(&store, &params.place)?;
    // Ghi dạng đủ để lần gửi không phải hỏi lại. Chưa hỏi được thì giữ chữ người dùng gõ.
    let desk = Desk::new(&ctx, key.clone());
    if let Ok(full) = ctx.app.keeper()?.resolve(&store, &place, &desk).await {
        place = full;
    }
    let link = VaultLink {
        store: store.id.clone(),
        place: place.to_string(),
    };
    let id = match params.id {
        Some(id) => {
            let change = VaultChange {
                name: Some(name),
                note: params.note,
                domains,
                enabled: None,
            };
            // Danh sách máy phải có tác dụng trước khi giá trị mới dùng được.
            ctx.db().change_vault_item(&id, &change)?;
            // Giá trị cũ sắp bị xóa khỏi két thì bản monitor giữ riêng cũng không được ở lại.
            monitor::vault::drop_copies(&ctx.app, &id)?;
            ctx.db().set_vault_link(&id, &link)?;
            id
        }
        None => ctx.db().add_vault_item(
            &key,
            &NewVaultItem {
                name,
                value: None,
                note: params.note.unwrap_or_default(),
                domains: domains.unwrap_or_default(),
                enabled: true,
                link: Some(link),
            },
        )?,
    };
    ctx.app.vault_changed();
    Ok(LinkedVaultItem { id })
}

#[derive(Deserialize, TS)]
struct NewLink {
    name: String,
    place: String,
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct LinkMany {
    store: String,
    items: Vec<NewLink>,
    /// Chung cho mọi mục.
    domains: Option<Vec<String>>,
}

async fn link_many(ctx: Ctx, params: LinkMany) -> Result<(), ApiError> {
    if params.items.len() > MOST {
        return Err(ApiError::invalid(format!(
            "at most {MOST} items can be added at a time"
        )));
    }
    let domains = clean_domains(&params.domains.unwrap_or_default())?;
    let key = ctx.vault_key().await?;
    let store = desk::open_store(&ctx.app, &key, &params.store)?;
    let mut new = vec![];
    for item in params.items {
        let name = vault_name(&item.name);
        check_name(&name)?;
        new.push(NewVaultItem {
            name,
            value: None,
            note: String::new(),
            domains: domains.clone(),
            enabled: true,
            link: Some(VaultLink {
                store: store.id.clone(),
                place: read(&store, &item.place)?.to_string(),
            }),
        });
    }
    ctx.db().add_vault_links(&new)?;
    ctx.app.vault_changed();
    Ok(())
}

#[derive(Deserialize, TS)]
struct TryPlace {
    store: String,
    place: String,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct TriedPlace {
    /// Số ký tự của giá trị. Giá trị thì không trả về. `null` khi còn phải chọn một trường.
    length: Option<u32>,
    /// Tên các trường của tài liệu ở chỗ này.
    fields: Vec<String>,
    /// Chỗ viết dạng đủ.
    place: String,
}

/// Giá trị và tên các trường lấy từ cùng một lượt đọc, kể cả khi người dùng đặt không giữ gì.
const JUST_READ: Duration = Duration::from_secs(5);

async fn try_place(ctx: Ctx, params: TryPlace) -> Result<TriedPlace, ApiError> {
    let key = ctx.vault_key().await?;
    let store = desk::open_store(&ctx.app, &key, &params.store)?;
    let typed = read(&store, &params.place)?;
    let keeper = ctx.app.keeper()?;
    let desk = Desk::new(&ctx, key);
    let fail = |trouble| failed(&store.id, trouble);
    let place = keeper.resolve(&store, &typed, &desk).await.map_err(fail)?;
    // Người dùng vừa bấm thử, nên lấy mới.
    keeper.forget_place(&store.id, &place);
    let found = keeper.read(&store, &place, JUST_READ, &desk).await;
    let fields = match store.config.kind().takes_whole_line() {
        true => vec![],
        false => keeper
            .fields(&store, &place, JUST_READ, &desk)
            .await
            .unwrap_or_default(),
    };
    let length = match found {
        Ok(found) => Some(u32::try_from(found.value.chars().count()).unwrap_or(u32::MAX)),
        // Tài liệu có nhiều trường thì đó là câu hỏi, không phải lỗi.
        Err(_) if place.field.is_none() && fields.len() > 1 => None,
        Err(trouble) => return Err(fail(trouble)),
    };
    ctx.app.keystores().note(&store.id, None);
    Ok(TriedPlace {
        length,
        fields,
        place: place.to_string(),
    })
}

/// Tên kho và lúc lấy gần nhất của những mục liên kết trong danh sách két.
pub(crate) fn describe_links(ctx: &Ctx, items: &mut [VaultItemView]) -> Result<(), ApiError> {
    if items.iter().all(|item| item.store.is_none()) {
        return Ok(());
    }
    let stores = ctx.db().vault_stores()?;
    // Cài đặt mạng hỏng (file chứng chỉ mất) thì danh sách vẫn phải đọc được.
    let keeper = ctx.app.keeper().ok();
    for item in items {
        let (Some(id), Some(place)) = (&item.store, &item.place) else {
            continue;
        };
        let Some(store) = stores.iter().find(|store| store.id == *id) else {
            continue;
        };
        item.store_name = Some(store.name.clone());
        // Một kho do bản app mới hơn tạo ra không được làm cả két không đọc được.
        item.fetched_at = desk::saved(store)
            .ok()
            .and_then(|saved| Place::read(saved.config.kind(), place).ok())
            .and_then(|place| keeper.as_ref()?.age(id, &place))
            .map(|age| now() - i64::try_from(age.as_millis()).unwrap_or(0));
    }
    Ok(())
}

/// Lỗi lấy giá trị của một mục liên kết, khi người dùng bấm xem hay chép.
pub(crate) fn link_error(store: &str, message: String) -> ApiError {
    let kind = match message.starts_with(SIGN_IN_NEEDED) {
        true => TroubleKind::SignIn,
        false => TroubleKind::Other,
    };
    failed(store, Trouble::new(kind, message))
}
