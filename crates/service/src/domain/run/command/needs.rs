//! Những gì lần chạy cần tới mà máy khác chưa chắc có: câu phải trả lời, mục trong két, profile AWS.

use std::{
    collections::{BTreeSet, HashMap},
    sync::Arc,
};

use s1post_local::vault_name;
use s1post_runner::{FileAccess, RunOptions, Selection, aws_profile_of, split_key};
use s1post_store::{Doc, StoreError, Tree, VariableDoc, Workspace, collection_to_model};
use serde_json::Value;

use super::RunCommandGap;
use crate::{
    ApiError,
    ctx::Ctx,
    domain::{
        request::questions::effective_auths,
        run::course::Leg,
        vault::{builds_names, items_named_in},
    },
};

/// Phần của một `Leg` phải đọc: collection của nó và mọi collection có request bị gửi kèm.
pub(super) struct Reach {
    /// Mỗi collection cùng ID những request sẽ gửi trong đó.
    collections: Vec<(Tree, Vec<String>)>,
    /// Các request đó cùng mọi cấp chứa chúng.
    docs: Vec<Arc<Doc>>,
}

impl Reach {
    pub fn read(files: &Workspace, leg: &Leg) -> Result<Self, StoreError> {
        let layers = &leg.layers;
        let shared = layers.environments.iter().chain([&layers.globals]);
        let shared: Vec<_> = shared.flat_map(|layer| &layer.variables).collect();
        let variable = |name: &str| {
            let found = shared.iter().find(|one| one.enabled && one.name == name)?;
            found.value.as_ref()?.as_str().map(str::to_owned)
        };
        let own: Vec<String> = leg.picks.iter().map(|pick| pick.id.clone()).collect();
        let along = files.sent_along(&own, split_key, &variable);
        let mut wanted: Vec<(String, Vec<String>)> = vec![(leg.tree.id.clone(), vec![])];
        let mut docs = vec![];
        let mut seen = BTreeSet::new();
        for id in own.into_iter().chain(along) {
            let lineage = files.lineage(&id);
            let Some(top) = lineage.last() else {
                continue;
            };
            for entry in &lineage {
                if seen.insert(entry.id.clone()) {
                    docs.push(entry.doc.clone());
                }
            }
            match wanted.iter_mut().find(|(known, _)| *known == top.id) {
                Some((_, ids)) if !ids.contains(&id) => ids.push(id),
                Some(_) => {}
                None => wanted.push((top.id.clone(), vec![id])),
            }
        }
        let collections = wanted
            .into_iter()
            .map(|(id, ids)| Ok((files.tree(&id)?, ids)));
        Ok(Self {
            collections: collections.collect::<Result<_, StoreError>>()?,
            docs,
        })
    }
}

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
}

impl Needs {
    pub fn add(&mut self, ctx: &Ctx, leg: &Leg, reach: &Reach) -> Result<(), ApiError> {
        let layers = &leg.layers;
        let files = FileAccess::new(&ctx.space()?.root);
        for (tree, ids) in &reach.collections {
            let collection = collection_to_model(tree);
            let options = RunOptions {
                environment: ctx.stack(&layers.environments)?,
                globals: ctx.stack(std::slice::from_ref(&layers.globals))?,
                selection: Selection::Only(ids.clone()),
                ..RunOptions::default()
            };
            let asked = s1post_runner::questions(&collection, &options, &files)?;
            for question in asked {
                if question.default.is_some() {
                    self.presets.insert(question.name);
                } else if !self.questions.contains(&question.name) {
                    self.questions.push(question.name);
                }
            }
            let mut auths = HashMap::new();
            effective_auths(&collection.nodes, collection.auth.as_ref(), &mut auths);
            let sent = ids.iter().filter_map(|id| *auths.get(id.as_str())?);
            self.aws.extend(sent.filter_map(aws_profile_of));
        }
        let shared = layers.environments.iter().chain([&layers.globals]);
        self.vault_needs(reach, shared.flat_map(|layer| &layer.variables));
        Ok(())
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
        ];
        found.into_iter().flatten().collect()
    }

    /// Két được gọi trong request, trong script, và trong những biến mà chúng dùng.
    fn vault_needs<'a>(&mut self, reach: &Reach, shared: impl Iterator<Item = &'a VariableDoc>) {
        let mut sent: Vec<Value> = vec![];
        for doc in &reach.docs {
            let mut value = serde_json::to_value(doc.as_ref()).unwrap_or_default();
            if let Some(fields) = value.as_object_mut() {
                // Ví dụ là bản chép của lần gửi cũ, không được gửi đi.
                fields.remove("examples");
                let scripts = fields.get("scripts").and_then(Value::as_object);
                for code in scripts.into_iter().flat_map(|all| all.values()) {
                    let code = code.as_str().unwrap_or_default();
                    self.vault_scripts |= code.contains(".vault.");
                    self.unlisted |= builds_names(code);
                }
            }
            sent.push(value);
        }
        let mut left: Vec<&VariableDoc> = shared.filter(|one| one.enabled).collect();
        let mut at = 0;
        while at < sent.len() {
            let text = sent[at].to_string();
            at += 1;
            left.retain(|one| {
                let used = text.contains(&format!("{{{{{}}}}}", one.name));
                if used {
                    sent.extend(one.value.clone());
                }
                !used
            });
        }
        let mut named = BTreeSet::new();
        sent.iter()
            .for_each(|value| items_named_in(value, &mut named));
        self.vault.extend(named.iter().map(|name| vault_name(name)));
    }
}
