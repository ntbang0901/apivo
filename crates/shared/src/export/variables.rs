//! Giá trị của biến khi ra file: mặc định là giá trị chung trong file, không kèm bí mật.

use s1post_runner::Redactor;
use s1post_store::VariableDoc;
use serde_json::Value;

use super::SecretsOf;
use crate::{
    Error,
    values::{self, secret_owner},
};

pub(super) struct Variables<'a> {
    /// `None` khi máy này chưa giữ gì cho workspace.
    store: Option<values::Values<'a>>,
    with_secrets: bool,
    with_local: bool,
    /// Các biến bí mật có giá trị trên máy này.
    pub secrets: Vec<SecretsOf>,
    pub local_values: u32,
    /// Biết các giá trị bí mật, để nhận ra khi chúng bị viết thẳng ở chỗ khác.
    pub known: Redactor,
}

impl<'a> Variables<'a> {
    pub fn new(
        store: Option<values::Values<'a>>,
        with_secrets: bool,
        with_local: bool,
        known: Redactor,
    ) -> Self {
        Self {
            store,
            with_secrets,
            with_local,
            secrets: vec![],
            local_values: 0,
            known,
        }
    }

    /// `layer` là nơi giá trị riêng của những biến này được cất.
    pub fn apply(&mut self, layer: &str, variables: &mut Vec<VariableDoc>) -> Result<(), Error> {
        let mut local = match self.store {
            Some(store) => store.db.local_values(store.workspace, layer)?,
            None => Default::default(),
        };
        let mut removed = vec![];
        for (index, variable) in variables.iter_mut().enumerate() {
            let own = local.remove(&variable.name);
            if variable.secret {
                self.secret(layer, variable)?;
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

    fn secret(&mut self, layer: &str, variable: &mut VariableDoc) -> Result<(), Error> {
        // Lời chỉ tới mục trong két không phải là bí mật.
        let pointer = variable.vault_item().is_some();
        let typed = variable.value.take().filter(|value| *value != "");
        if pointer {
            variable.value = typed.clone();
        }
        let Some(store) = self.store else {
            // File đọc thẳng từ app khác mang sẵn giá trị, và vừa bị bỏ ở trên.
            if typed.is_some() && !pointer {
                self.note(layer, &variable.name);
            }
            return Ok(());
        };
        let owner = secret_owner(store.workspace, layer);
        if !store.db.has_secret(&owner, &variable.name)? {
            return Ok(());
        }
        self.note(layer, &variable.name);
        let value = store.secret(layer, &variable.name);
        if self.with_secrets {
            variable.value = value?.map(Value::from);
        } else if let Ok(Some(value)) = value {
            // Biến đang tắt không nằm trong giá trị gộp, nên vẫn học riêng ở đây.
            self.known.hide(&value);
        }
        Ok(())
    }

    fn note(&mut self, layer: &str, name: &str) {
        match self.secrets.last_mut().filter(|last| last.item == layer) {
            Some(last) => last.variables.push(name.to_owned()),
            None => self.secrets.push(SecretsOf {
                item: layer.to_owned(),
                name: String::new(),
                variables: vec![name.to_owned()],
            }),
        }
    }
}
