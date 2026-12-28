//! The finder prepared for the open workspace.

use s1post_scan::{CustomPattern, Scanner};
use s1post_shared::scan::{self, has_vault_values, secret_values, vault_values};
pub(super) use s1post_shared::scan::{Spot, spots, spots_in_comments, spots_in_text, units};

use crate::{ApiError, ctx::Ctx, values::Layer};

impl Ctx {
    /// The open workspace's finder: the same sensitive names as the masker, the values in secret
    /// variables and the vault, and the user's patterns.
    pub(super) async fn secret_scanner(&self) -> Result<Scanner, ApiError> {
        self.secret_scanner_with(self.known_secrets().await?)
    }

    pub(super) fn secret_scanner_with(&self, known: Vec<String>) -> Result<Scanner, ApiError> {
        Ok(scan::scanner(known, &self.custom_patterns()?))
    }

    pub(super) fn scan_salt(&self) -> Result<String, ApiError> {
        Ok(scan::salt(self.db())?)
    }

    pub(super) fn custom_patterns(&self) -> Result<Vec<CustomPattern>, ApiError> {
        Ok(scan::custom_patterns(self.db())?)
    }

    pub(super) async fn known_secrets(&self) -> Result<Vec<String>, ApiError> {
        let layers = self.files(|files| Ok(Layer::all(files))).await?;
        let mut known = secret_values(self.values()?, &layers)?;
        if has_vault_values(self.db())?
            // A locked vault is skipped: do not ask for a password just to detect.
            && let Some(key) = self.app.vault_key().await?
        {
            known.extend(vault_values(self.db(), &key)?);
        }
        Ok(known)
    }
}
