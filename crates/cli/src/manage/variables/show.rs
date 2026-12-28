//! Prints environments and their variables.

use anyhow::Result;
use s1post_core::value_to_text;
use s1post_shared::values::secret_owner;
use s1post_store::{Doc, GLOBALS, VariableDoc};
use serde_json::{Value, json};

use super::{
    super::{
        find,
        out::{Out, table},
        space::Space,
    },
    read,
};
use crate::fail::Fail;

const HIDDEN: &str = "••••";

pub(super) fn list(space: &Space, out: &Out, filter: Option<&str>) -> Result<()> {
    let wanted = filter.map(find::folded);
    let mut all = vec![];
    let mut rows = vec![["NAME", "VARIABLES", "FILE"].map(str::to_owned).to_vec()];
    for id in space.files.environments() {
        let entry = space.files.get(id)?;
        let Doc::Environment(doc) = entry.doc.as_ref() else {
            continue;
        };
        if let Some(wanted) = &wanted
            && !find::folded(&doc.name).contains(wanted)
        {
            continue;
        }
        let file = find::relative(&space.files, &entry.path);
        all.push(json!({
            "id": entry.id,
            "name": doc.name,
            "file": file,
            "extends": doc.extends,
            "variables": doc.variables.len(),
        }));
        rows.push(vec![
            doc.name.clone(),
            doc.variables.len().to_string(),
            file,
        ]);
    }
    if all.is_empty() && !out.json {
        out.note(match filter {
            Some(_) => "No environments match",
            None => "No environments yet. Create one with: s1post env create <NAME>",
        });
        return Ok(());
    }
    out.emit(&Value::from(all), || table(&rows))
}

/// A variable as this machine sees it. Secret values are never printed.
pub(super) struct Seen {
    pub(super) name: String,
    pub(super) value: Option<Value>,
    pub(super) secret: bool,
    pub(super) enabled: bool,
    pub(super) has_value: bool,
    /// The value in use is this machine's own, not the one in the file.
    pub(super) local: bool,
    pub(super) shared: Option<Value>,
    pub(super) description: String,
}

impl Seen {
    fn json(&self) -> Value {
        let mut all = json!({
            "name": self.name,
            "value": self.value,
            "secret": self.secret,
            "enabled": self.enabled,
            "local": self.local,
            "description": self.description,
        });
        if self.secret {
            all["hasValue"] = json!(self.has_value);
        }
        if self.local {
            all["shared"] = json!(self.shared);
        }
        all
    }

    fn row(&self) -> Vec<String> {
        let value = match &self.value {
            Some(value) => value_to_text(value),
            None if self.has_value => HIDDEN.to_owned(),
            None => String::new(),
        };
        let mut notes = vec![];
        if self.secret {
            notes.push(if self.has_value {
                "secret"
            } else {
                "secret, no value"
            });
        }
        if self.local {
            notes.push(if self.has_value {
                "this machine only"
            } else {
                "removed by a script on this machine"
            });
        }
        if !self.enabled {
            notes.push("disabled");
        }
        vec![
            self.name.clone(),
            value.replace('\n', " "),
            notes.join(", "),
        ]
    }
}

pub(super) fn seen(space: &Space, scope: &str, variables: &[VariableDoc]) -> Result<Vec<Seen>> {
    let db = space.db()?;
    let mut local = match db {
        Some(db) => db.local_values(space.local_id(db)?, scope)?,
        None => Default::default(),
    };
    let mut all = vec![];
    for variable in variables {
        let mut seen = Seen {
            name: variable.name.clone(),
            value: variable.value.clone(),
            secret: variable.secret,
            enabled: variable.enabled,
            has_value: variable.value.is_some(),
            local: false,
            shared: variable.value.clone(),
            description: variable.description.clone(),
        };
        if variable.secret {
            let kept = match db {
                Some(db) => {
                    let owner = secret_owner(space.local_id(db)?, scope);
                    db.has_secret(&owner, &variable.name)?
                }
                None => false,
            };
            // Only a reference to the vault is printed; any other value of a secret variable is not.
            seen.value = variable.vault_item().and(variable.value.clone());
            seen.has_value = kept || seen.value.is_some();
        } else if let Some(value) = local.get(&variable.name) {
            // `None` means a script removed this variable on this machine.
            seen.value.clone_from(value);
            seen.has_value = value.is_some();
            seen.local = *value != variable.value;
        }
        all.push(seen);
    }
    for variable in variables {
        local.remove(&variable.name);
    }
    for (name, value) in local {
        if let Some(value) = value {
            all.push(Seen {
                name,
                value: Some(value),
                secret: false,
                enabled: true,
                has_value: true,
                local: true,
                shared: None,
                description: String::new(),
            });
        }
    }
    Ok(all)
}

pub(super) fn get(space: &Space, out: &Out, id: &str, name: Option<&str>) -> Result<()> {
    let (doc, _) = read(space, id)?;
    let all = seen(space, id, &doc.variables)?;
    let Some(name) = name else {
        let variables: Vec<Value> = all.iter().map(Seen::json).collect();
        let json = if id == GLOBALS {
            json!({"variables": variables})
        } else {
            let entry = space.files.get(id)?;
            json!({
                "id": id,
                "name": doc.name,
                "file": find::relative(&space.files, &entry.path),
                "extends": doc.extends,
                "variables": variables,
            })
        };
        if all.is_empty() && !out.json {
            out.note("No variables yet");
            return Ok(());
        }
        let rows: Vec<_> = all.iter().map(Seen::row).collect();
        return out.emit(&json, || table(&rows));
    };
    let wanted = find::normal(name);
    let same = all.iter().filter(|one| find::normal(&one.name) == wanted);
    // Of two variables with one name, the last enabled one is used.
    let one = same.max_by_key(|one| one.enabled);
    let one = one.ok_or_else(|| Fail::not_found(format!("no variable named \"{name}\"")))?;
    if one.secret && one.value.is_none() && !out.json {
        return Err(Fail::refused(format!(
            "{name} is a secret variable, so it is not printed. View it in the app, or let send and run use it directly"
        ))
        .into());
    }
    out.emit(&one.json(), || {
        one.value.as_ref().map(value_to_text).unwrap_or_default() + "\n"
    })
}
