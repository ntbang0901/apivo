//! ReadyAPI environments: each has its own properties and service addresses, and becomes an environment of
//! the app. The active one overrides the project's properties and addresses.

use std::collections::BTreeMap;

use s1post_store::{EnvironmentDoc, VariableDoc};

use super::{
    convert::Converter,
    expand::{Declared, Owner, Scope},
    project::Project,
};
use crate::{looks_secret, xml::Element};

/// The variable holding the address of a service that differs by environment.
pub struct Service {
    variable: String,
    address: String,
    /// The active environment has an address for this service, so every call goes there.
    always: bool,
}

impl Service {
    /// The address written on the request, turned into a variable when the environment can decide it.
    pub fn address(&self, written: String) -> String {
        match self.always || written == self.address {
            true => format!("{{{{{}}}}}", self.variable),
            false => written,
        }
    }
}

fn all<'a>(project: &Project<'a>) -> impl Iterator<Item = &'a Element> {
    project.root.children_named("environment")
}

fn active<'a>(project: &Project<'a>) -> Option<&'a Element> {
    let name = project.root.value("activeEnvironment");
    all(project).find(|one| one.value("name") == name)
}

fn properties(environment: &Element) -> impl Iterator<Item = (String, String)> {
    environment
        .children_named("property")
        .map(|one| (one.child_text("name"), one.child_text("value")))
        .filter(|(name, _)| !name.is_empty())
}

fn endpoints(environment: &Element) -> impl Iterator<Item = (&str, String)> {
    environment
        .children_named("service")
        .map(|one| {
            let address = one.child_text("endpoint").trim().to_owned();
            (one.value("name"), address)
        })
        .filter(|(name, address)| !name.is_empty() && !address.is_empty())
}

/// Properties of the active environment override project properties of the same name.
pub fn override_with_active(project: &Project, declared: &mut Vec<Declared>) {
    let Some(environment) = active(project) else {
        return;
    };
    for (name, value) in properties(environment) {
        let same = declared
            .iter_mut()
            .find(|one| one.owner == Owner::Project && one.name == name);
        match same {
            Some(same) => same.value = value,
            None => declared.push(Declared {
                owner: Owner::Project,
                label: String::new(),
                name: name.to_owned(),
                value,
            }),
        }
    }
}

impl Converter<'_> {
    /// Each service that some environment has its own address for gets a variable.
    pub(super) fn services(&mut self) {
        let current = active(self.project);
        let current: BTreeMap<&str, String> = current.into_iter().flat_map(endpoints).collect();
        for (name, first) in all(self.project).flat_map(endpoints) {
            if self.services.contains_key(name) {
                continue;
            }
            let address = current.get(name).cloned().or_else(|| {
                let interface = self.find_interface(name)?;
                let found = interface.child("endpoints")?.child("endpoint")?;
                Some(found.text().trim().to_owned())
            });
            let address = address.unwrap_or(first);
            let wanted = format!(
                "{}_url",
                name.split_whitespace().collect::<Vec<_>>().join("_")
            );
            let variable = self.variables.add(&wanted, &address);
            let service = Service {
                variable,
                address,
                always: current.contains_key(name),
            };
            self.services.insert(name.to_owned(), service);
        }
    }

    /// An app environment for each ReadyAPI environment. Secret values are remembered so they do not
    /// stay elsewhere in the collection.
    pub(super) fn environments(&mut self) -> Vec<EnvironmentDoc> {
        let mut found = vec![];
        for environment in all(self.project) {
            let mut variables = vec![];
            for (name, value) in properties(environment) {
                let name = self.names.of(&Owner::Project, &name);
                let value = self.expand(&value, &Scope::default());
                let secret = looks_secret(&name, &value);
                if secret && !value.is_empty() {
                    let secrets = &mut self.variables.secrets;
                    if secrets.iter().all(|(known, _)| *known != value) {
                        secrets.push((value.clone(), name.clone()));
                    }
                }
                variables.push(VariableDoc {
                    secret,
                    ..VariableDoc::new(&name, value.as_str())
                });
            }
            for (service, address) in endpoints(environment) {
                if let Some(service) = self.services.get(service) {
                    variables.push(VariableDoc::new(&service.variable, address));
                }
            }
            found.push(EnvironmentDoc {
                name: environment.value("name").to_owned(),
                variables,
                ..EnvironmentDoc::default()
            });
        }
        if !found.is_empty() {
            let count = found.len();
            self.note(match active(self.project) {
                Some(one) => format!(
                    "ReadyAPI environments imported: {count}. Collection variables take the values \
                     of the active environment \"{}\"; choose another environment to run against \
                     it",
                    one.value("name")
                ),
                None => format!(
                    "ReadyAPI environments imported: {count}; choose one before running to use its \
                     addresses and properties"
                ),
            });
        }
        found
    }
}
