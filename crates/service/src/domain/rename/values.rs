//! Giá trị trên máy này, thứ không file nào nhắc tới: giá trị riêng và bí mật.

use s1post_exchange::uses;
use s1post_store::Kind;
use serde_json::Value;

use super::{reach::Reach, undo::Undo};
use crate::{ApiError, ctx::Ctx};

/// Một giá trị trên máy này có `{{tên}}` bên trong.
#[derive(Clone)]
pub(super) struct Mention {
    pub scope: String,
    pub name: String,
    pub value: String,
    pub secret: bool,
}

impl Mention {
    fn read(&self, ctx: &Ctx) -> Result<Option<String>, ApiError> {
        if self.secret {
            let owner = ctx.secret_owner(&self.scope)?;
            return Ok(ctx.db().secret(ctx.app.key()?, &owner, &self.name)?);
        }
        let space = &ctx.space()?.id;
        let value = ctx.db().local_value(space, &self.scope, &self.name)?;
        Ok(match value.flatten() {
            Some(Value::String(text)) => Some(text),
            _ => None,
        })
    }

    fn write(&self, ctx: &Ctx, text: &str) -> Result<(), ApiError> {
        let db = ctx.db();
        if !self.secret {
            let space = &ctx.space()?.id;
            db.set_local_value(space, &self.scope, &self.name, Some(&Value::from(text)))?;
            return Ok(());
        }
        let owner = ctx.secret_owner(&self.scope)?;
        let mut rows = db.secrets(&owner)?.into_iter();
        let row = rows.find(|row| row.name == self.name);
        let info = row.map(|row| row.info).unwrap_or_default();
        db.put_secret(ctx.app.key()?, &owner, &self.name, text, &info)?;
        Ok(())
    }

    /// Đổi `before` thành `after`. Giá trị đã được đặt lại từ lúc đó thì để nguyên.
    pub fn swap(&self, ctx: &Ctx, before: &str, after: &str) -> Result<(), ApiError> {
        if self.read(ctx)?.as_deref() == Some(before) {
            self.write(ctx, after)?;
        }
        Ok(())
    }
}

/// ID những nơi mà giá trị riêng của máy có thể nhắc tới biến này.
pub(super) fn value_places(reach: &Reach) -> Vec<String> {
    let holds = |kind| matches!(kind, Kind::Collection | Kind::Environment);
    let spots = reach.spots.iter();
    let spots = spots.filter(|spot| spot.sees && holds(spot.kind));
    spots.map(|spot| spot.id.clone()).collect()
}

/// Những giá trị trên máy này có `{{name}}`, gồm cả bí mật vì chúng cũng được thay biến lúc gửi.
pub(super) fn mentions(ctx: &Ctx, places: &[String], name: &str) -> Result<Vec<Mention>, ApiError> {
    let db = ctx.db();
    let space = &ctx.space()?.id;
    let mut found = vec![];
    for scope in places {
        let mut add = |name_of: String, value: String, secret| {
            if !uses::in_template(&value, name).is_empty() {
                found.push(Mention {
                    scope: scope.clone(),
                    name: name_of,
                    value,
                    secret,
                });
            }
        };
        for (own, value) in db.local_values(space, scope)? {
            if let Some(Value::String(value)) = value {
                add(own, value, false);
            }
        }
        let owner = ctx.secret_owner(scope)?;
        for row in db.secrets(&owner)? {
            if let Some(value) = db.secret(ctx.app.key()?, &owner, &row.name)? {
                add(row.name, value, true);
            }
        }
    }
    Ok(found)
}

/// Những nơi mà giá trị dưới tên `to` sẽ mất nếu biến `from` mang tên đó. File không nhắc tới chúng nên
/// chỉ tìm trong tài liệu thì không thấy.
pub(super) fn held_values(
    ctx: &Ctx,
    scopes: &[String],
    from: &str,
    to: &str,
) -> Result<Vec<String>, ApiError> {
    let db = ctx.db();
    let space = &ctx.space()?.id;
    let mut held = vec![];
    for scope in scopes {
        let own = |name| Ok::<_, ApiError>(db.local_value(space, scope, name)?.flatten());
        let kept = own(to)?;
        let owner = ctx.secret_owner(scope)?;
        let is_held = (kept.is_some() && kept != own(from)?)
            || (db.has_secret(&owner, to)? && {
                let key = ctx.app.key()?;
                db.secret(key, &owner, to)? != db.secret(key, &owner, from)?
            });
        if is_held {
            held.push(scope.clone());
        }
    }
    Ok(held)
}

/// Giá trị riêng của máy đi theo tên mới, và `{{tên cũ}}` nằm trong chúng cũng đổi.
pub(super) fn move_values(
    ctx: &Ctx,
    scopes: &[String],
    layers: &[String],
    name: &str,
    to: &str,
    undo: &mut Undo,
) -> Result<(), ApiError> {
    for scope in scopes {
        move_value(ctx, scope, name, to)?;
    }
    for one in mentions(ctx, layers, name)? {
        let uses = uses::in_template(&one.value, name);
        let after = uses::renamed(&one.value, &uses, to);
        one.write(ctx, &after)?;
        undo.value(one, after);
    }
    Ok(())
}

pub(super) fn move_value(ctx: &Ctx, scope: &str, from: &str, to: &str) -> Result<(), ApiError> {
    let db = ctx.db();
    let space = ctx.space()?.id.clone();
    if let Some(value) = db.local_value(&space, scope, from)? {
        db.set_local_value(&space, scope, to, value.as_ref())?;
        db.forget_local_value(&space, scope, from)?;
    } else {
        // Dấu "script đã xóa biến này" của một biến cũ cùng tên sẽ làm biến vừa đổi tên mất giá trị.
        db.forget_local_value(&space, scope, to)?;
    }
    let owner = ctx.secret_owner(scope)?;
    let row = db.secrets(&owner)?.into_iter().find(|row| row.name == from);
    if let Some(row) = row
        && let Some(value) = db.secret(ctx.app.key()?, &owner, from)?
    {
        db.put_secret(ctx.app.key()?, &owner, to, &value, &row.info)?;
        db.remove_secret(&owner, from)?;
    }
    Ok(())
}
