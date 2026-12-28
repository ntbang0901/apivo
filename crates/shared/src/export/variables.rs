//! Variable values on the way out: by default the shared value in the file, without secrets.

use s1post_runner::Redactor;
use s1post_store::VariableDoc;
use serde_json::Value;

use super::SecretsOf;
use crate::{
    Error,
    values::{self, secret_owner},
};

pub(super) struct Variables<'a> {
    /// `None` when this machine holds nothing for the workspace yet.
    store: Option<values::Values<'a>>,
    with_secrets: bool,
    with_local: bool,
    /// Secret variables that have a value on this machine.
    pub secrets: Vec<SecretsOf>,
    pub local_values: u32,
    /// Knows the secret values, to recognize them when they are typed directly somewhere else.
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

    /// `layer` is where the private values of these variables are stored.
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
                // A script deleted the variable on this machine.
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
        // What remains are variables a script created that are not in the file yet.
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
        // A pointer to a vault item is not a secret.
        let pointer = variable.vault_item().is_some();
        let typed = variable.value.take().filter(|value| *value != "");
        if pointer {
            variable.value = typed.clone();
        }
        let Some(store) = self.store else {
            // A file read straight from another app carries its values, and they were just dropped
            // above.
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
            // A disabled variable is not among the merged values, so it is still learned separately
            // here.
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
