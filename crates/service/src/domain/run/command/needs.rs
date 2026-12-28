//! Những gì lần chạy cần tới mà máy khác chưa chắc có: câu phải trả lời, mục trong két, profile AWS.

use std::collections::BTreeSet;

use s1post_core::{Scope, Variable};
use s1post_local::vault_name;
use s1post_runner::{FileAccess, Outside, RunOptions, Selection, ahead, split_key};
use s1post_store::{Doc, Scripts, StoreError, Workspace, collection_to_model};
use serde_json::Value;

use super::RunCommandGap;
use crate::{
    domain::{
        run::course::Leg,
        vault::{builds_names, items_named_in},
    },
    values::Layer,
};

#[derive(Default)]
pub(super) struct Needs {
    /// Những câu không có sẵn giá trị.
    pub questions: Vec<String>,
    /// Những câu có sẵn giá trị.
    presets: BTreeSet<String>,
    vault: BTreeSet<String>,
    /// Có tên mục chỉ ghép được lúc script chạy, nên `vault` chưa đủ.
    unlisted: bool,
    pub vault_scripts: bool,
    pub aws: BTreeSet<String>,
    logins: Vec<String>,
}

impl Needs {
    pub fn read(files: &Workspace, legs: &[Leg]) -> Result<Self, StoreError> {
        let mut needs = Self::default();
        for leg in legs {
            needs.add(files, leg)?;
        }
        Ok(needs)
    }

    fn add(&mut self, files: &Workspace, leg: &Leg) -> Result<(), StoreError> {
        let layers = &leg.layers;
        let options = RunOptions {
            environment: written(&layers.environments),
            globals: written(std::slice::from_ref(&layers.globals)),
            selection: Selection::Only(leg.picks.iter().map(|pick| pick.id.clone()).collect()),
            ..RunOptions::default()
        };
        let outside = Outside {
            files: &FileAccess::new(files.root()),
            is_logged_in: &|_| false,
            find: &|key| files.request_at_home(key, split_key),
            has_answer: &|_, _| false,
        };
        let found = ahead(&collection_to_model(&leg.tree), &options, &outside)
            .map_err(|error| StoreError::Refused(error.to_string()))?;
        for question in found.questions {
            if question.default.is_some() {
                self.presets.insert(question.name);
            } else if !self.questions.contains(&question.name) {
                self.questions.push(question.name);
            }
        }
        let items = found.vault.iter();
        self.vault.extend(items.map(|name| vault_name(name)));
        self.aws.extend(found.aws_profiles);
        self.logins.extend(found.logins);
        for id in &found.requests {
            for entry in files.lineage(id) {
                self.add_scripts(scripts_of(&entry.doc));
            }
        }
        Ok(())
    }

    fn add_scripts(&mut self, scripts: Option<&Scripts>) {
        for code in scripts
            .into_iter()
            .flat_map(|all| [&all.before_request, &all.after_response])
        {
            self.vault_scripts |= code.contains(".vault.");
            self.unlisted |= builds_names(code);
            let mut names = BTreeSet::new();
            items_named_in(&Value::from(code.as_str()), &mut names);
            self.vault.extend(names.iter().map(|name| vault_name(name)));
        }
    }

    /// `answers` là tên câu hỏi kèm biến môi trường của nó.
    pub fn gaps(&self, answers: Vec<(String, String)>) -> Vec<RunCommandGap> {
        let (names, variables): (Vec<_>, Vec<_>) = answers.into_iter().unzip();
        let found = [
            (!names.is_empty()).then_some(RunCommandGap::Questions { names, variables }),
            (!self.presets.is_empty()).then(|| RunCommandGap::Presets {
                names: self.presets.iter().cloned().collect(),
            }),
            (!self.vault.is_empty() || self.unlisted).then(|| RunCommandGap::Vault {
                names: self.vault.iter().cloned().collect(),
                unlisted: self.unlisted,
            }),
            self.vault_scripts.then_some(RunCommandGap::VaultScripts),
            (!self.aws.is_empty()).then(|| RunCommandGap::Aws {
                profiles: self.aws.iter().cloned().collect(),
            }),
            (!self.logins.is_empty()).then(|| RunCommandGap::Logins {
                requests: self.logins.clone(),
            }),
        ];
        found.into_iter().flatten().collect()
    }
}

/// Biến như ghi trong file. Giá trị riêng của máy này thì máy khác không thấy. Layer đứng sau thắng.
fn written(layers: &[Layer]) -> Scope {
    let mut scope = Scope::default();
    for one in layers.iter().flat_map(|layer| &layer.variables) {
        if one.enabled {
            scope.values.retain(|old| old.key != one.name);
            let value = one.value.clone().unwrap_or_else(|| "".into());
            scope.values.push(Variable::new(&one.name, value));
        }
    }
    scope
}

fn scripts_of(doc: &Doc) -> Option<&Scripts> {
    match doc {
        Doc::Collection(doc) => Some(&doc.scripts),
        Doc::Folder(doc) => Some(&doc.scripts),
        Doc::Request(doc) => Some(&doc.scripts),
        Doc::Environment(_) | Doc::Dataset(_) | Doc::WebSocket(_) | Doc::Grpc(_) | Doc::Mock(_) => {
            None
        }
    }
}
