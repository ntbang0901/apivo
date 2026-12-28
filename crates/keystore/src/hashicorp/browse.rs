//! Browsing mounts, folders and the fields of a secret. Only KV can be browsed: reading a dynamic
//! secret to look at it creates a new account.

use serde_json::Value;

use super::{Engine, Vault, written};
use crate::{
    Entry, Page, Trouble, TroubleKind,
    place::{escape, unescape},
};

impl Vault<'_> {
    /// An empty `at` is the list of mounts, one ending in `:` or `/` is a folder, anything else is
    /// a secret.
    pub async fn browse(&self, at: &str, query: &str) -> Result<Page, Trouble> {
        let mut entries = match at {
            "" => self.mounts().await?,
            folder if folder.ends_with([':', '/']) => self.folder(folder).await?,
            secret => self.fields_at(secret).await?,
        };
        let wanted = query.trim().to_lowercase();
        entries.retain(|entry| entry.name.to_lowercase().contains(&wanted));
        Ok(Page {
            entries,
            next: None,
        })
    }

    async fn mounts(&self) -> Result<Vec<Entry>, Trouble> {
        let path = "sys/internal/ui/mounts";
        let answer = self.authed("GET", path, &[]).await?;
        let body = self.answered(&answer, path)?;
        let listed = body["data"]["secret"].as_object().into_iter().flatten();
        let mut entries: Vec<Entry> = listed
            .filter_map(|(name, mount)| {
                let engine = match mount["type"].as_str()? {
                    "kv" if mount["options"]["version"] == "2" => Engine::Kv2,
                    "kv" | "generic" => Engine::Kv1,
                    _ => return None,
                };
                let mount = name.trim_matches('/');
                Some(Entry {
                    name: format!("{mount}/"),
                    place: format!("{}{mount}:", engine.prefix()),
                    folder: true,
                })
            })
            .collect();
        entries.sort_by(|one, other| one.name.cmp(&other.name));
        Ok(entries)
    }

    async fn folder(&self, at: &str) -> Result<Vec<Entry>, Trouble> {
        let located = written(&unescape(at.trim_end_matches('/'))).ok_or_else(|| {
            Trouble::other("the location to browse must start with kv1: or kv2:")
        })??;
        let mut path = match located.engine {
            Engine::Kv1 => located.mount.clone(),
            Engine::Kv2 => format!("{}/metadata", located.mount),
            Engine::Raw => return Err(Trouble::other("only KV secrets can be browsed")),
        };
        if !located.path.is_empty() {
            path = format!("{path}/{}", located.path);
        }
        // Some proxies block the `LIST` method.
        let answer = self.authed("GET", &path, &[("list", "true")]).await?;
        if answer.status == 404 {
            let body: Value = serde_json::from_slice(&answer.body).unwrap_or_default();
            if body["errors"].as_array().is_some_and(Vec::is_empty) {
                return Ok(vec![]);
            }
        }
        if answer.status == 403 {
            return Err(Trouble::new(
                TroubleKind::Denied,
                format!(
                    "the token may not list this location. It needs list permission on \
                        \"{path}\", or type the path straight into the location box"
                ),
            ));
        }
        let body = self.answered(&answer, &path)?;
        let keys = body["data"]["keys"].as_array().into_iter().flatten();
        Ok(keys
            .filter_map(Value::as_str)
            .map(|key| Entry {
                name: key.to_owned(),
                place: format!("{at}{}", escape(key)),
                folder: key.ends_with('/'),
            })
            .collect())
    }

    async fn fields_at(&self, secret: &str) -> Result<Vec<Entry>, Trouble> {
        let place = crate::Place::read(crate::Kind::HashiCorp, secret).map_err(Trouble::other)?;
        if written(&place.path).is_some_and(|at| at.is_ok_and(|at| at.engine == Engine::Raw)) {
            return Err(Trouble::other(
                "a dynamic secret creates a new account on every read, so its fields cannot be \
                    previewed",
            ));
        }
        let fetched = self.read(&place).await?;
        let fields = fetched.value.as_object().into_iter().flatten();
        Ok(fields
            .map(|(name, _)| Entry {
                name: name.clone(),
                place: place.with_field(name).to_string(),
                folder: false,
            })
            .collect())
    }
}
