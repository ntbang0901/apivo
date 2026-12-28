//! The environments, global variables and `.env` files of an import.

use std::collections::{HashMap, HashSet};

use s1post_exchange::{Bundle, ENVIRONMENT_ID};
use s1post_local::EnvFile;
use s1post_store::{Doc, EnvironmentDoc, GLOBALS, Place, Tree, VariableDoc, new_id};
use serde::Deserialize;
use serde_json::Value;
use ts_rs::TS;

use super::{Desk, DotenvChoice, Job, Take, TakeGlobals, Writer, take_secrets};
use crate::{
    Error,
    import::{globals, old_id, plan::Row, same_environment},
};

struct Planned<'p> {
    id: String,
    old: Option<String>,
    doc: &'p EnvironmentDoc,
    /// Name in the workspace, which may differ from the name in the file.
    name: &'p str,
    take: Take,
    job: usize,
}

impl<D: Desk> Writer<'_, D> {
    /// `names` are the environment names by row ID.
    pub(super) fn environments(
        &mut self,
        jobs: &[Job],
        names: &HashMap<&str, Vec<String>>,
    ) -> Result<(), D::Error> {
        let mut used = HashSet::new();
        let mut planned: Vec<Planned> = vec![];
        for (job, (row, bundle, choice)) in jobs.iter().enumerate() {
            if row.is_dotenv() {
                continue;
            }
            let found = bundle.environments.iter().zip(&names[&*row.id]);
            for ((doc, name), take) in found.zip(&choice.environments) {
                if *take == Take::Skip {
                    continue;
                }
                let old = same_environment(doc, name, self.desk.files());
                let old = old.filter(|id| !used.contains(id));
                let free = |id: &&str| self.desk.files().get(id).is_err() && !used.contains(*id);
                let id = match &old {
                    Some(id) if *take == Take::Replace => id.clone(),
                    _ => old_id(doc).filter(free).map_or_else(new_id, str::to_owned),
                };
                used.insert(id.clone());
                if let Some(old) = old_id(doc) {
                    self.environments.insert(old.to_owned(), id.clone());
                }
                planned.push(Planned {
                    id,
                    old,
                    doc,
                    name,
                    take: *take,
                    job,
                });
            }
        }
        let by_name: HashMap<(usize, &str), &str> = planned
            .iter()
            .map(|one| ((one.job, one.doc.name.as_str()), one.id.as_str()))
            .collect();
        for one in &planned {
            self.job = Some(one.job);
            let mut doc = one.doc.clone();
            doc.extra.remove(ENVIRONMENT_ID);
            doc.extends = doc.extends.and_then(|base| {
                let named = by_name
                    .get(&(one.job, base.as_str()))
                    .map(|id| (*id).to_owned());
                self.environment_id(&base).or(named)
            });
            self.environment(one, doc)?;
        }
        Ok(())
    }

    pub(super) fn environment_id(&self, id: &str) -> Option<String> {
        let imported = self.environments.get(id).cloned();
        imported.or_else(|| {
            self.desk
                .files()
                .environments()
                .iter()
                .find(|known| *known == id)
                .cloned()
        })
    }

    fn environment(&mut self, plan: &Planned, mut doc: EnvironmentDoc) -> Result<(), D::Error> {
        let (id, old) = (&plan.id, plan.old.as_deref());
        plan.name.clone_into(&mut doc.name);
        let secrets = take_secrets(&mut doc.variables);
        let known = old
            .map(|old| self.desk.files().get(old))
            .transpose()?
            .map(|entry| entry.doc.clone());
        let id = match (plan.take, old, known.as_deref()) {
            (Take::Replace, Some(old), Some(Doc::Environment(known))) => {
                // Other apps do not have these, so their absence from a file does not mean they
                // should be removed.
                let kept =
                    |new: String, old: &str| if new.is_empty() { old.to_owned() } else { new };
                doc.color = kept(doc.color, &known.color);
                doc.description = kept(doc.description, &known.description);
                doc.extends = doc.extends.or_else(|| known.extends.clone());
                self.desk
                    .replace(old, &with_id(id, Doc::Environment(doc)))?
            }
            _ => {
                self.name_copy(&mut doc.name, old)?;
                self.desk
                    .insert(&with_id(id, Doc::Environment(doc)), &Place::default())?
            }
        };
        self.fill_secrets(&id, secrets)?;
        self.imported(&id, &plan.doc.name)
    }

    pub(super) fn globals(
        &mut self,
        incoming: &[VariableDoc],
        take: TakeGlobals,
    ) -> Result<(), D::Error> {
        if take == TakeGlobals::Skip || incoming.is_empty() {
            return Ok(());
        }
        let mut incoming = incoming.to_vec();
        let mut known = globals(self.desk.files());
        if take == TakeGlobals::Missing {
            incoming.retain(|one| known.iter().all(|known| known.name != one.name));
        }
        let secrets = take_secrets(&mut incoming);
        self.done.globals += incoming.len();
        for one in incoming {
            match known.iter_mut().find(|known| known.name == one.name) {
                Some(known) => {
                    // A private value beats the value in the file, so leaving it would keep the new
                    // value from being used.
                    self.desk.forget_value(GLOBALS, &one.name)?;
                    *known = one;
                }
                None => known.push(one),
            }
        }
        self.desk.set_variables(GLOBALS, known)?;
        self.fill_secrets(GLOBALS, secrets)
    }

    pub(super) fn dotenv(
        &mut self,
        row: &Row,
        bundle: &Bundle,
        choice: &DotenvChoice,
    ) -> Result<(), D::Error> {
        let id = match &choice.into {
            Some(id) => id.clone(),
            None => {
                let name = choice.name.trim();
                if name.is_empty() {
                    return Err(Error::invalid("an environment needs a name").into());
                }
                let doc = EnvironmentDoc {
                    name: name.to_owned(),
                    ..EnvironmentDoc::default()
                };
                self.desk
                    .insert(&Tree::leaf(Doc::Environment(doc)), &Place::default())?
            }
        };
        fill(self.desk, &id, &choice.variables)?;
        if choice.watch {
            let path = row.disk_path();
            let path = path.ok_or_else(|| {
                Error::refused(
                    "only a file picked from this machine can be \
                    watched",
                )
            })?;
            let seen = bundle.environments.first();
            self.desk.watch(
                EnvFile {
                    environment: id.clone(),
                    path: path.display().to_string(),
                    // The file may have changed since the preview. Left empty so the first check
                    // compares the content.
                    stamp: String::new(),
                },
                seen.map_or(&[], |one| &one.variables),
            )?;
        }
        self.imported(&id, &choice.name)
    }
}

fn with_id(id: &str, doc: Doc) -> Tree {
    Tree {
        id: id.to_owned(),
        ..Tree::leaf(doc)
    }
}

/// A variable taken from a `.env` file; its value stays on this machine.
#[derive(Clone, Deserialize, TS)]
pub struct EnvValue {
    pub name: String,
    pub value: String,
    pub secret: bool,
}

/// Sets values for the variables of an environment. The workspace file only records that a variable
/// exists.
pub fn fill<D: Desk>(desk: &mut D, environment: &str, values: &[EnvValue]) -> Result<(), D::Error> {
    let mut variables = desk.variables(environment)?;
    let mut secrets = vec![];
    for one in values {
        let known = variables.iter().position(|known| known.name == one.name);
        let at = known.unwrap_or_else(|| {
            variables.push(VariableDoc {
                name: one.name.clone(),
                ..VariableDoc::default()
            });
            variables.len() - 1
        });
        let variable = &mut variables[at];
        if one.secret && !variable.secret {
            variable.secret = true;
            variable.value = None;
        }
        secrets.push(variable.secret);
    }
    desk.set_variables(environment, variables)?;
    for (one, secret) in values.iter().zip(secrets) {
        desk.set_value(
            environment,
            &one.name,
            &Value::from(one.value.clone()),
            secret,
        )?;
    }
    Ok(())
}
