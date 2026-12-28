//! Đổi các tài liệu khi cất: biến nào giữ giá trị, đặt tên gì, thay ở đâu.

use std::collections::{BTreeSet, HashSet};

use s1post_core::value_to_text;
use s1post_local::{Key, NewVaultItem, check_vault_name, vault_name};
use s1post_runner::{HostRule, VAULT_PREFIX};
use s1post_scan::{SHORT, Scanner};
use s1post_store::{Doc, Field, GLOBALS, HeaderPreset, MANIFEST, Save, VariableDoc, Workspace};
use serde_json::Value;

use super::{
    chosen::{Secret, free_name, names},
    fix::{MovedSecret, ScanLeft, ScanMoved},
    replace::{self, Replacement},
    sources::{Source, mentions},
    spots::spots,
    undo::{ScanChange, Undo},
};
use crate::{ApiError, ctx::Ctx};

/// Một biến vừa đổi thành biến bí mật: nơi giữ, tên, chỗ khác có trỏ vào nó được không.
type Held = (String, String, bool);

/// Biến bí mật có sẵn từ trước: nơi giữ, tên, giá trị.
type Kept = (String, String, String);

/// Việc cất, đang làm dở.
pub(super) struct Move<'a> {
    ctx: &'a Ctx,
    scanner: &'a Scanner,
    sources: Vec<Source>,
    pub undo: Undo,
    moved: Vec<MovedSecret>,
    left: BTreeSet<(String, String)>,
    /// Tên những mẫu header còn giữ giá trị.
    presets: BTreeSet<String>,
    /// Tên mọi biến, kể cả biến vừa khai.
    names: HashSet<String>,
    kept: Vec<Kept>,
}

impl<'a> Move<'a> {
    pub fn new(ctx: &'a Ctx, scanner: &'a Scanner, sources: Vec<Source>) -> Result<Self, ApiError> {
        Ok(Self {
            ctx,
            scanner,
            names: names(&sources),
            kept: kept(ctx, &sources)?,
            undo: Undo::new(ctx.space()?.id.clone()),
            moved: vec![],
            left: BTreeSet::new(),
            presets: BTreeSet::new(),
            sources,
        })
    }

    /// Mẫu header không nằm trong cây nên việc cất không sửa chúng, chỉ nói ra để người dùng tự sửa.
    pub fn leave_in_presets(&mut self, value: &str, presets: &[HeaderPreset]) {
        let is_long = value.chars().count() >= SHORT;
        let holds = |field: &Field| {
            let held = field.value.as_deref().unwrap_or_default();
            held == value || is_long && held.contains(value)
        };
        let holding = presets
            .iter()
            .filter(|preset| preset.headers.iter().any(holds));
        self.presets
            .extend(holding.map(|preset| preset.name.clone()));
    }

    /// Cất giá trị bí mật trước khi sửa file, vì file có thể đang giữ bản duy nhất.
    fn remember(&mut self, scope: &str, name: &str, value: &str) -> Result<(), ApiError> {
        let owner = self.ctx.secret_owner(scope)?;
        if !self.ctx.db().has_secret(&owner, name)? {
            self.undo.secrets.push((owner, name.to_owned()));
        }
        self.ctx.set_value(scope, name, &Value::from(value), true)?;
        self.undo.scopes.insert(scope.to_owned());
        Ok(())
    }

    /// Biến mà cả giá trị là bí mật thì chính nó thành biến bí mật. `reference` có là khi giá trị vào
    /// két. Biến có giá trị riêng trên máy này thì vẫn gửi giá trị đó, nên giá trị đó mới là thứ được
    /// cất, và chỗ đang viết `value` không được trỏ vào nó.
    fn hold(&mut self, value: &str, reference: Option<&str>) -> Result<Vec<Held>, ApiError> {
        let mut held: Vec<Held> = vec![];
        for source in &mut self.sources {
            let id = source.id.clone();
            for doc in source.docs() {
                for variable in replace::holders(doc, value) {
                    variable.secret = true;
                    variable.value = reference.map(Value::from);
                    let one = (id.clone(), variable.name.clone(), variable.enabled);
                    if !held.contains(&one) {
                        held.push(one);
                    }
                }
            }
        }
        for (scope, name, is_usable) in &mut held {
            let space = &self.ctx.space()?.id;
            let own = self.ctx.db().local_value(space, scope, name)?.flatten();
            let own_text = own.as_ref().map(value_to_text);
            if let Some(own) = own {
                self.undo.locals.push((scope.clone(), name.clone(), own));
            }
            match own_text.filter(|own| own != value) {
                Some(own) => {
                    *is_usable = false;
                    self.remember(scope, name, &own)?;
                }
                None if reference.is_none() => self.remember(scope, name, value)?,
                None => {}
            }
        }
        Ok(held)
    }

    /// Không nơi nào được đọc trước `owner` có biến cùng tên. Biến môi trường thắng biến collection,
    /// nên trỏ vào tên bị che là gửi đi một giá trị khác.
    fn is_reachable(&self, owner: &str, name: &str) -> bool {
        !self.sources.iter().any(|source| {
            let Some(doc) = source.shown().filter(|_| source.id != owner) else {
                return false;
            };
            let wins = match doc {
                Doc::Environment(_) => source.id != GLOBALS,
                Doc::Collection(_) => owner == GLOBALS,
                Doc::Folder(_)
                | Doc::Request(_)
                | Doc::WebSocket(_)
                | Doc::Grpc(_)
                | Doc::Dataset(_)
                | Doc::Mock(_) => false,
            };
            let mut variables = replace::variables(doc).iter();
            wins && variables.any(|variable| variable.enabled && variable.name == name)
        })
    }

    /// Biến bí mật đã có sẵn giá trị này ở nơi `scope` nhìn thấy được.
    fn existing(&self, scope: &str, value: &str) -> Option<String> {
        [scope, GLOBALS].into_iter().find_map(|id| {
            let mut here = self.kept.iter().filter(|(owner, _, _)| owner == id);
            here.find(|(_, name, kept)| kept == value && self.is_reachable(id, name))
                .map(|(_, name, _)| name.clone())
        })
    }

    /// Nơi khai biến cho giá trị này: collection đang dùng nó, hoặc biến toàn cục khi nhiều nơi dùng.
    fn scope_for(&self, value: &str, users: &[usize]) -> String {
        let homes: BTreeSet<&str> = users
            .iter()
            .map(|index| &self.sources[*index])
            .filter(|source| source.shown().is_some_and(|doc| mentions(doc, value)))
            .map(|source| source.home.as_str())
            .collect();
        match Vec::from_iter(homes)[..] {
            [only] => only.to_owned(),
            _ => GLOBALS.to_owned(),
        }
    }

    fn declare(&mut self, scope: &str, name: &str) {
        for source in self.sources.iter_mut().filter(|source| source.id == scope) {
            for doc in source.docs() {
                if let Some(variables) = replace::variables_mut(doc) {
                    variables.push(VariableDoc {
                        name: name.to_owned(),
                        secret: true,
                        enabled: true,
                        ..VariableDoc::default()
                    });
                }
            }
        }
    }

    pub fn keep_in_variable(&mut self, secret: &Secret, users: &[usize]) -> Result<(), ApiError> {
        // Chỗ dùng được xác định trước khi biến nào đổi thành bí mật.
        let scope = self.scope_for(&secret.value, users);
        let held = self.hold(&secret.value, None)?;
        let used_elsewhere = users.iter().any(|index| {
            self.sources[*index]
                .shown()
                .is_some_and(|doc| mentions(doc, &secret.value))
        });
        if !used_elsewhere {
            let name = held
                .first()
                .map_or_else(String::new, |(_, name, _)| name.clone());
            self.moved.push(MovedSecret {
                name,
                places: held.len(),
            });
            return Ok(());
        }
        // Biến vừa đổi thành bí mật ở nơi mọi chỗ đều thấy thì dùng luôn nó.
        let shared = held
            .iter()
            .find(|(owner, name, is_usable)| {
                *is_usable
                    && (owner == &scope || owner == GLOBALS)
                    && self.is_reachable(owner, name)
            })
            .map(|(_, name, _)| name.clone());
        let name = match shared {
            Some(name) => name,
            None => match self.existing(&scope, &secret.value) {
                Some(name) => name,
                None => {
                    let name = free_name(&self.names, &secret.hint);
                    self.remember(&scope, &name, &secret.value)?;
                    self.declare(&scope, &name);
                    self.names.insert(name.clone());
                    name
                }
            },
        };
        let how = Replacement {
            value: secret.value.clone(),
            reference: format!("{{{{{name}}}}}"),
            script: Some(format!("pm.variables.get('{name}')")),
        };
        self.apply(name, &how, held.len(), users)
    }

    /// Két chung cho mọi workspace, nên cùng một khóa cất từ workspace thứ hai thì dùng lại mục đã
    /// có. Khác giá trị hay khác máy được nhận thì không phải mục đó.
    fn same_entry(&self, key: &Key, new: &NewVaultItem) -> Result<Option<String>, ApiError> {
        let db = self.ctx.db();
        let Some(item) = db.vault_item(&new.name)? else {
            return Ok(None);
        };
        let is_same = item.enabled
            && item.domains == new.domains
            && db.vault_value(key, &item.id)? == new.value;
        Ok(is_same.then_some(item.id))
    }

    pub fn keep_in_vault(
        &mut self,
        secret: &Secret,
        users: &[usize],
        key: &Key,
        name: &str,
        domains: &[String],
    ) -> Result<(), ApiError> {
        let name = vault_name(name);
        check_vault_name(&name).map_err(ApiError::invalid)?;
        let rules = HostRule::list(domains).map_err(ApiError::invalid)?;
        let new = NewVaultItem {
            name: name.clone(),
            value: Some(secret.value.clone()),
            note: String::new(),
            domains: rules.iter().map(HostRule::to_string).collect(),
            enabled: true,
            link: None,
        };
        match self.same_entry(key, &new)? {
            Some(id) => self.undo.borrowed = Some(id),
            None => self.undo.vault = Some(self.ctx.db().add_vault_item(key, &new)?),
        }
        let reference = format!("{{{{{VAULT_PREFIX}{name}}}}}");
        let held = self.hold(&secret.value, Some(&reference))?;
        let how = Replacement {
            value: secret.value.clone(),
            reference,
            script: None,
        };
        self.apply(name, &how, held.len(), users)
    }

    fn apply(
        &mut self,
        name: String,
        how: &Replacement,
        held: usize,
        users: &[usize],
    ) -> Result<(), ApiError> {
        let mut places = held;
        for index in users {
            let source = &mut self.sources[*index];
            let mut here = 0;
            let id = source.id.clone();
            for doc in source.docs() {
                if !mentions(doc, &how.value) {
                    continue;
                }
                let found = spots(self.scanner, doc)?;
                let done = replace::replace(doc, how, &found)?;
                here = here.max(done.places);
                let left = done.left.into_iter();
                self.left.extend(left.map(|pointer| (id.clone(), pointer)));
            }
            places += here;
        }
        self.moved.push(MovedSecret { name, places });
        Ok(())
    }

    /// Ghi các phần tử đã đổi, rồi trả về những gì giao diện cần đưa vào tab đang mở.
    pub fn finish(mut self, files: &mut Workspace) -> Result<(ScanMoved, Undo), ApiError> {
        let left = self
            .left
            .iter()
            .map(|(item, pointer)| {
                let source = self.sources.iter().find(|source| &source.id == item);
                let name = source.and_then(Source::shown).map(Doc::name);
                ScanLeft {
                    item: item.clone(),
                    name: name.unwrap_or_default().to_owned(),
                    pointer: pointer.clone(),
                }
            })
            .chain(self.presets.iter().map(|name| ScanLeft {
                item: MANIFEST.to_owned(),
                name: name.clone(),
                pointer: String::new(),
            }))
            .collect();
        self.sources.retain(|source| {
            let file = source.file.as_ref();
            let draft = source.draft.as_ref();
            file.is_some_and(|(before, now, _)| before != now)
                || draft.is_some_and(|(before, now)| before != now)
        });
        let saves: Vec<Save> = self
            .sources
            .iter()
            .filter_map(|source| {
                let (before, now, revision) = source.file.as_ref()?;
                (before != now).then(|| Save {
                    id: source.id.clone(),
                    doc: now.clone(),
                    expected: Some(revision.clone()),
                })
            })
            .collect();
        let ids: Vec<String> = saves.iter().map(|save| save.id.clone()).collect();
        let befores: Vec<Doc> = self
            .sources
            .iter()
            .filter(|source| ids.contains(&source.id))
            .filter_map(|source| source.file.as_ref().map(|(before, _, _)| before.clone()))
            .collect();
        let revisions = files.save_all(saves).inspect_err(|_| {
            // Không ghi được thì mục vừa thêm vào két cũng bỏ, để làm lại được.
            if let Some(id) = self.undo.vault.take() {
                let _ = self.ctx.db().remove_vault_items(&[id]);
            }
        })?;
        // Biến đã là bí mật trong file rồi mới bỏ bản chữ thường, để hỏng giữa chừng không mất giá trị.
        let space = &self.ctx.space()?.id;
        for (scope, name, _) in &self.undo.locals {
            self.ctx.db().forget_local_value(space, scope, name)?;
        }
        self.undo.files = ids
            .iter()
            .cloned()
            .zip(befores)
            .zip(revisions)
            .map(|((id, before), revision)| (id, before, revision))
            .collect();
        let mut items = vec![];
        for source in self.sources {
            let saved = match source.file {
                Some(_) if ids.contains(&source.id) => Some(ScanChange::file(files, &source.id)?),
                _ => None,
            };
            let draft = match source.draft {
                Some((before, now)) => {
                    let draft = (source.id.clone(), before, now.clone());
                    self.undo.drafts.push(draft);
                    Some(now)
                }
                None => None,
            };
            items.push(ScanChange {
                id: source.id,
                draft,
                saved,
            });
        }
        let moved = ScanMoved {
            moved: self.moved,
            items,
            left,
            undo: String::new(),
        };
        Ok((moved, self.undo))
    }
}

/// Mọi biến bí mật đang bật của collection và biến toàn cục, cùng giá trị trên máy này.
fn kept(ctx: &Ctx, sources: &[Source]) -> Result<Vec<Kept>, ApiError> {
    let mut found = vec![];
    for source in sources {
        let doc = match source.shown() {
            Some(doc @ Doc::Collection(_)) => doc,
            Some(doc) if source.id == GLOBALS => doc,
            _ => continue,
        };
        let variables = replace::variables(doc).iter();
        for variable in variables.filter(|one| one.secret && one.enabled) {
            if let Some(value) = ctx.secret(&source.id, &variable.name)? {
                found.push((source.id.clone(), variable.name.clone(), value));
            }
        }
    }
    Ok(found)
}
