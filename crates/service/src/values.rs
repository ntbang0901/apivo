//! The values variables really take.
//!
//! Workspace files hold shared values. This machine's local values live outside the files and win;
//! scripts only change local values, so running requests never dirties Git.

use s1post_core::Scope;
use s1post_shared::values::Values;
pub(crate) use s1post_shared::values::{Layer, Merged, secret_owner};
use serde_json::Value;

use crate::{ApiError, ctx::Ctx};

impl Ctx {
    pub(crate) fn values(&self) -> Result<Values<'_>, ApiError> {
        Ok(Values {
            db: self.db(),
            workspace: &self.space()?.id,
        })
    }

    /// Where the secret values of a layer are kept.
    pub(crate) fn secret_owner(&self, layer: &str) -> Result<String, ApiError> {
        Ok(secret_owner(&self.space()?.id, layer))
    }

    pub(crate) fn merge(&self, layer: &Layer) -> Result<Merged, ApiError> {
        Ok(self.values()?.merge(layer)?)
    }

    /// Merges layers; later ones win.
    pub(crate) fn stack(&self, layers: &[Layer]) -> Result<Scope, ApiError> {
        Ok(self.values()?.stack(layers)?)
    }

    pub(crate) fn secret(&self, layer: &str, name: &str) -> Result<Option<String>, ApiError> {
        Ok(self.values()?.secret(layer, name)?)
    }

    pub(crate) fn set_value(
        &self,
        layer: &str,
        name: &str,
        value: &Value,
        secret: bool,
    ) -> Result<(), ApiError> {
        Ok(self.values()?.set(layer, name, value, secret)?)
    }
}
