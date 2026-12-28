//! The workspace's own colour.

use s1post_store::Manifest;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::{WorkspaceInfo, change_manifest};
use crate::{ApiError, AppEvent, ctx::Ctx};

const LOOK: &str = "look";

/// How much the background leans to the accent colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Tint {
    #[default]
    None,
    Soft,
    Strong,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub(crate) struct Look {
    /// `#rrggbb`. Empty uses the app's colour.
    accent: String,
    tint: Tint,
}

impl Look {
    /// Wrongly typed parts in the file are skipped, which beats not opening the workspace.
    pub fn read(value: &Value) -> Option<Self> {
        let value = value.as_object()?;
        let tint = value.get("tint").cloned().unwrap_or_default();
        Some(Self {
            accent: value
                .get("accent")
                .and_then(Value::as_str)
                .and_then(hex)
                .unwrap_or_default(),
            tint: serde_json::from_value(tint).unwrap_or_default(),
        })
    }

    pub fn shared(manifest: &Manifest) -> Option<Self> {
        Self::read(manifest.extra.get(LOOK)?).filter(|look| !look.accent.is_empty())
    }
}

fn hex(text: &str) -> Option<String> {
    let digits = text.trim().strip_prefix('#')?;
    if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let digits = match digits.len() {
        3 => digits.chars().flat_map(|digit| [digit, digit]).collect(),
        6 => digits.to_owned(),
        _ => return None,
    };
    Some(format!("#{}", digits.to_lowercase()))
}

#[derive(Deserialize, TS)]
pub(crate) struct SetLook {
    /// `null` unsets the colour there.
    look: Option<Look>,
    /// Writes to `s1post.yaml` for everyone. This machine's own colour is dropped so the shared one
    /// shows at once.
    shared: bool,
}

pub(super) async fn set(ctx: Ctx, params: SetLook) -> Result<WorkspaceInfo, ApiError> {
    let id = ctx.space()?.id.clone();
    let look = match params.look {
        Some(look) if look.accent.is_empty() => Some(look),
        Some(look) => Some(Look {
            accent: hex(&look.accent)
                .ok_or_else(|| ApiError::invalid("a color must look like #rrggbb"))?,
            ..look
        }),
        None => None,
    };
    if params.shared {
        ctx.db().paint_workspace(&id, None)?;
        let look = look.filter(|look| !look.accent.is_empty());
        let look = look.map(serde_json::to_value).transpose()?;
        return change_manifest(&ctx, &id, |manifest| {
            match look {
                Some(look) => drop(manifest.extra.insert(LOOK.into(), look)),
                None => drop(manifest.extra.remove(LOOK)),
            };
        })
        .await;
    }
    let look = look.map(serde_json::to_value).transpose()?;
    ctx.db().paint_workspace(&id, look.as_ref())?;
    ctx.emit(AppEvent::WorkspaceChanged);
    ctx.app.emit(None, AppEvent::WorkspacesChanged);
    super::info(ctx, crate::route::Nothing {}).await
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_look_typed_by_hand_is_read_as_far_as_it_makes_sense() {
        let read = |value| Look::read(&value).unwrap();
        let look = read(json!({ "accent": " #3D7BE8 ", "tint": "soft" }));
        assert_eq!((look.accent.as_str(), look.tint), ("#3d7be8", Tint::Soft));
        assert_eq!(read(json!({ "accent": "#ABC" })).accent, "#aabbcc");
        for wrong in ["xanh", "#12", "#12345", "#ggg", "#ééé", ""] {
            assert_eq!(read(json!({ "accent": wrong, "tint": 3 })), Look::default());
        }
        assert_eq!(Look::read(&json!("đỏ")), None);
    }
}
