//! Giá trị của biến khi ra file: mặc định là giá trị chung trong file, không kèm bí mật.

use s1post_runner::Redactor;
use s1post_store::VariableDoc;
use serde_json::Value;

use super::super::SecretsOf;
use crate::{ApiError, ctx::Ctx};

pub(super) struct Values<'a> {
    ctx: &'a Ctx,
    with_secrets: bool,
    with_local: bool,
    /// Các biến bí mật có giá trị trên máy này.
    pub secrets: Vec<SecretsOf>,
    pub local_values: u32,
    /// Biết các giá trị bí mật, để nhận ra khi chúng bị viết thẳng ở chỗ khác.
    pub known: Redactor,
}

impl<'a> Values<'a> {
    pub fn new(ctx: &'a Ctx, with_secrets: bool, with_local: bool, known: Redactor) -> Self {
        Self {
            ctx,
            with_secrets,
            with_local,
            secrets: vec![],
            local_values: 0,
            known,
        }
    }

    /// `layer` là nơi giá trị riêng của những biến này được cất.
    pub fn apply(&mut self, layer: &str, variables: &mut Vec<VariableDoc>) -> Result<(), ApiError> {
        let space = self.ctx.space()?;
        let owner = self.ctx.secret_owner(layer)?;
        let mut local = self.ctx.db().local_values(&space.id, layer)?;
        let mut removed = vec![];
        for (index, variable) in variables.iter_mut().enumerate() {
            let own = local.remove(&variable.name);
            if variable.secret {
                self.secret(&owner, layer, variable)?;
                continue;
            }
            match own {
                Some(Some(value)) if Some(&value) != variable.value.as_ref() => {
                    self.local_values += 1;
                    if self.with_local {
                        variable.value = Some(value);
                    }
                }
                // Script đã xóa biến trên máy này.
                Some(None) => {
                    self.local_values += 1;
                    if self.with_local {
                        removed.push(index);
                    }
                }
                _ => {}
            }
        }
        for index in removed.into_iter().rev() {
            variables.remove(index);
        }
        // Còn lại là biến script tạo ra, chưa có trong file.
        for (name, value) in local {
            let Some(value) = value else {
                continue;
            };
            self.local_values += 1;
            if self.with_local {
                variables.push(VariableDoc::new(name, value));
            }
        }
        Ok(())
    }

    fn secret(
        &mut self,
        owner: &str,
        layer: &str,
        variable: &mut VariableDoc,
    ) -> Result<(), ApiError> {
        // Lời chỉ tới mục trong két không phải là bí mật.
        let pointer = variable.vault_item().is_some();
        let typed = variable.value.take().filter(|value| *value != "");
        if pointer {
            variable.value = typed.clone();
        }
        if !self.ctx.db().has_secret(owner, &variable.name)? {
            return Ok(());
        }
        match self.secrets.last_mut().filter(|last| last.item == layer) {
            Some(last) => last.variables.push(variable.name.clone()),
            None => self.secrets.push(SecretsOf {
                item: layer.to_owned(),
                name: String::new(),
                variables: vec![variable.name.clone()],
            }),
        }
        let value = self.ctx.secret(layer, &variable.name);
        if self.with_secrets {
            variable.value = value?.map(Value::from);
        } else if let Ok(Some(value)) = value {
            // Biến đang tắt không nằm trong giá trị gộp, nên vẫn học riêng ở đây.
            self.known.hide(&value);
        }
        Ok(())
    }
}
