//! Giá trị thật sự được dùng của các biến.
//!
//! File của workspace giữ giá trị chung. Giá trị riêng của máy này nằm ngoài file và thắng giá trị
//! chung; script chỉ sửa giá trị riêng, nên chạy request không làm bẩn Git.

use std::collections::BTreeSet;

use s1post_core::{Scope, Variable};
use s1post_local::SecretInfo;
use s1post_store::{Doc, GLOBALS, VariableDoc, Workspace};
use serde_json::Value;

use crate::{ApiError, ctx::Ctx};

/// Các biến khai báo ở một nơi: environment, collection hoặc biến toàn cục.
#[derive(Clone, Debug, Default)]
pub(crate) struct Layer {
    pub id: String,
    pub name: String,
    pub variables: Vec<VariableDoc>,
}

/// Biến của một layer sau khi ghép giá trị riêng của máy này.
#[derive(Clone, Debug, Default)]
pub(crate) struct Merged {
    pub scope: Scope,
    /// Tên các biến mà script đã xóa trên máy này.
    pub gone: BTreeSet<String>,
}

impl Layer {
    pub fn read(files: &Workspace, id: &str) -> Option<Self> {
        let entry = files.get(id).ok()?;
        let variables = match entry.doc.as_ref() {
            Doc::Environment(doc) => doc.variables.clone(),
            Doc::Collection(doc) => doc.variables.clone(),
            Doc::Folder(_)
            | Doc::Request(_)
            | Doc::Dataset(_)
            | Doc::WebSocket(_)
            | Doc::Grpc(_)
            | Doc::Mock(_) => return None,
        };
        Some(Self {
            id: entry.id.clone(),
            name: entry.doc.name().to_owned(),
            variables,
        })
    }

    pub fn globals(files: &Workspace) -> Self {
        Self::read(files, GLOBALS).unwrap_or_default()
    }

    /// Environment và những environment mà nó lấy biến từ đó, cái gốc đứng đầu.
    pub fn environments(files: &Workspace, id: &str) -> Vec<Self> {
        let mut chain = vec![];
        let mut next = Some(id.to_owned());
        while let Some(id) = next {
            // Hai environment trỏ vào nhau thì dừng ở vòng đầu.
            if chain.iter().any(|layer: &Self| layer.id == id) {
                break;
            }
            let Some(layer) = Self::read(files, &id) else {
                break;
            };
            next = match files.get(&id).map(|entry| entry.doc.clone()).as_deref() {
                Ok(Doc::Environment(doc)) => doc.extends.clone(),
                _ => None,
            };
            chain.push(layer);
        }
        chain.reverse();
        chain
    }
}

pub(crate) fn secret_owner(workspace: &str, layer: &str) -> String {
    format!("values/{workspace}/{layer}")
}

impl Ctx {
    /// Nơi giữ giá trị bí mật của một layer.
    pub(crate) fn secret_owner(&self, layer: &str) -> Result<String, ApiError> {
        Ok(secret_owner(&self.space()?.id, layer))
    }

    pub(crate) fn merge(&self, layer: &Layer) -> Result<Merged, ApiError> {
        let space = self.space()?;
        let mut local = self.db().local_values(&space.id, &layer.id)?;
        let mut merged = Merged {
            scope: Scope {
                id: Some(layer.id.clone()),
                name: Some(layer.name.clone()),
                ..Scope::default()
            },
            ..Merged::default()
        };
        for variable in &layer.variables {
            let own = local.get(&variable.name).cloned();
            if own == Some(None) {
                continue;
            }
            let value = if variable.secret {
                let own = self.secret(&layer.id, &variable.name)?.map(Value::from);
                // Không có giá trị riêng thì dùng mục trong két mà file chỉ tới.
                own.or_else(|| variable.vault_item().and(variable.value.clone()))
            } else {
                own.flatten().or_else(|| variable.value.clone())
            };
            merged.scope.values.push(Variable {
                kind: variable.secret.then(|| "secret".to_owned()),
                disabled: !variable.enabled,
                ..Variable::new(&variable.name, value.unwrap_or_else(|| "".into()))
            });
        }
        for variable in &layer.variables {
            if local.get(&variable.name) != Some(&None) {
                local.remove(&variable.name);
            }
        }
        // Còn lại là biến script tạo ra, chưa có trong file, và biến script đã xóa.
        for (name, value) in local {
            match value {
                Some(value) => merged.scope.values.push(Variable::new(name, value)),
                None => {
                    merged.gone.insert(name);
                }
            }
        }
        Ok(merged)
    }

    /// Ghép nhiều layer thành một; layer đứng sau thắng.
    pub(crate) fn stack(&self, layers: &[Layer]) -> Result<Scope, ApiError> {
        let mut result = Scope::default();
        for layer in layers {
            let next = self.merge(layer)?;
            let replaced = |name: &str| {
                next.gone.contains(name)
                    || next
                        .scope
                        .values
                        .iter()
                        .any(|variable| variable.key == name && !variable.disabled)
            };
            result.values.retain(|variable| !replaced(&variable.key));
            result.values.extend(next.scope.values);
            result.id = next.scope.id;
            result.name = next.scope.name;
        }
        Ok(result)
    }

    pub(crate) fn secret(&self, layer: &str, name: &str) -> Result<Option<String>, ApiError> {
        let owner = self.secret_owner(layer)?;
        if !self.db().has_secret(&owner, name)? {
            return Ok(None);
        }
        Ok(self.db().secret(self.app.key()?, &owner, name)?)
    }

    pub(crate) fn set_value(
        &self,
        layer: &str,
        name: &str,
        value: &Value,
        secret: bool,
    ) -> Result<(), ApiError> {
        if secret {
            let owner = self.secret_owner(layer)?;
            let text = s1post_core::value_to_text(value);
            let info = SecretInfo::default();
            self.db()
                .put_secret(self.app.key()?, &owner, name, &text, &info)?;
        } else {
            let space = self.space()?;
            self.db()
                .set_local_value(&space.id, layer, name, Some(value))?;
        }
        Ok(())
    }

    /// Ghi lại những gì script đã đổi. Trả về có gì đổi không.
    pub(crate) fn absorb(
        &self,
        layer: &str,
        before: &Scope,
        after: &Scope,
    ) -> Result<bool, ApiError> {
        let names: BTreeSet<&String> = before
            .values
            .iter()
            .chain(&after.values)
            .map(|variable| &variable.key)
            .collect();
        let mut changed = false;
        for name in names {
            let new = after.get(name);
            if before.get(name) == new {
                continue;
            }
            changed = true;
            let secret = before.values.iter().chain(&after.values).any(|variable| {
                variable.key == *name && variable.kind.as_deref() == Some("secret")
            });
            match new {
                Some(value) => self.set_value(layer, name, value, secret)?,
                None if secret => {
                    let owner = self.secret_owner(layer)?;
                    self.db().remove_secret(&owner, name)?;
                }
                None => {
                    let space = self.space()?;
                    self.db().set_local_value(&space.id, layer, name, None)?;
                }
            }
        }
        Ok(changed)
    }
}
