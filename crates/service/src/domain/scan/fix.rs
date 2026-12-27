//! Cất giá trị tìm được vào biến bí mật hoặc két, rồi thay mọi chỗ cùng giá trị.

use std::collections::{BTreeSet, HashSet};

use s1post_local::{Key, NewVaultItem, check_vault_name, vault_name};
use s1post_runner::{HostRule, VAULT_PREFIX};
use s1post_scan::Scanner;
use s1post_store::{Doc, GLOBALS, Save, VariableDoc, Workspace};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::{
    ScanItem,
    chosen::{Secret, chosen, free_name, names},
    ignore::ScanSpotRef,
    replace::{self, Replacement},
    sources::{Source, mentions, sources, users},
    spots::spots,
    undo::{ScanChange, Undo},
};
use crate::{ApiError, AppEvent, ErrorCode, ctx::Ctx};

#[derive(Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(super) enum MoveTarget {
    Variable,
    Vault { name: String, domains: Vec<String> },
}

#[derive(Deserialize, TS)]
pub(super) struct MoveParams {
    /// Thư mục của workspace cần làm, thiếu là workspace đang mở.
    #[ts(optional)]
    root: Option<String>,
    /// Bản đang sửa của mọi phần tử khác với file.
    drafts: Vec<ScanItem>,
    places: Vec<ScanSpotRef>,
    target: MoveTarget,
}

#[derive(Serialize, TS)]
pub(super) struct MovedSecret {
    /// Tên biến hoặc tên mục trong két đang giữ giá trị.
    name: String,
    /// Số chỗ đã thay.
    places: usize,
}

#[derive(Serialize, TS)]
pub(super) struct ScanLeft {
    item: String,
    name: String,
    pointer: String,
}

#[derive(Serialize, TS)]
pub(super) struct ScanMoved {
    moved: Vec<MovedSecret>,
    items: Vec<ScanChange>,
    /// Những chỗ còn giữ giá trị, người dùng phải tự sửa.
    left: Vec<ScanLeft>,
    /// Đưa lại bằng `scan.undo`.
    undo: String,
}

/// Một biến vừa đổi thành biến bí mật: nơi giữ, tên, đang bật không.
type Held = (String, String, bool);

/// Biến bí mật có sẵn từ trước: nơi giữ, tên, giá trị.
type Kept = (String, String, String);

/// Việc cất, đang làm dở.
struct Move<'a> {
    ctx: &'a Ctx,
    scanner: &'a Scanner,
    sources: Vec<Source>,
    undo: Undo,
    moved: Vec<MovedSecret>,
    left: BTreeSet<(String, String)>,
    /// Tên mọi biến, kể cả biến vừa khai.
    names: HashSet<String>,
    kept: Vec<Kept>,
}

impl Move<'_> {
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
    /// két. Trả về nơi giữ, tên và trạng thái bật của những biến đó.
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
        if reference.is_none() {
            for (scope, name, _) in &held {
                self.remember(scope, name, value)?;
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
                Doc::Folder(_) | Doc::Request(_) | Doc::WebSocket(_) => false,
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

    fn keep_in_variable(&mut self, secret: &Secret, users: &[usize]) -> Result<(), ApiError> {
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
            .find(|(owner, name, enabled)| {
                *enabled && (owner == &scope || owner == GLOBALS) && self.is_reachable(owner, name)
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

    fn keep_in_vault(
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
    fn finish(mut self, files: &mut Workspace) -> Result<(ScanMoved, Undo), ApiError> {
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

pub(super) async fn keep(ctx: Ctx, params: MoveParams) -> Result<ScanMoved, ApiError> {
    let ctx = ctx.at(params.root.clone()).await?;
    let scanner = ctx.secret_scanner().await?;
    let key = match params.target {
        MoveTarget::Variable => None,
        MoveTarget::Vault { .. } => Some(ctx.app.vault_key().await?.ok_or_else(|| {
            ApiError::new(
                ErrorCode::VaultLocked,
                "két đang khóa. Mở khóa rồi làm lại việc này",
            )
        })?),
    };
    let salt = ctx.scan_salt()?;
    let inside = ctx.clone();
    let work = move |files: &mut Workspace| {
        files.reload()?;
        let sources = sources(files, params.drafts)?;
        Ok(run(
            &inside,
            &scanner,
            sources,
            &params.places,
            &params.target,
            key.as_ref(),
            &salt,
        )
        .and_then(|work| work.finish(files)))
    };
    let (mut done, mut undo) = ctx.files(work).await??;
    let left: Vec<_> = done
        .left
        .iter()
        .map(|one| (one.item.clone(), one.pointer.clone()))
        .collect();
    undo.places = ctx
        .db()
        .store_scan_values(&ctx.space()?.id, &undo.keys, &left)?;
    let scopes: Vec<String> = undo.scopes.iter().cloned().collect();
    let used_vault = undo.vault.is_some();
    done.undo = ctx.app.scan().keep_undo(undo);
    ctx.emit(AppEvent::ValuesChanged { scopes });
    if used_vault {
        ctx.app.emit(None, AppEvent::VaultChanged);
    }
    ctx.emit(AppEvent::ScanChanged);
    Ok(done)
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

fn run<'a>(
    ctx: &'a Ctx,
    scanner: &'a Scanner,
    sources: Vec<Source>,
    places: &[ScanSpotRef],
    target: &MoveTarget,
    key: Option<&Key>,
    salt: &str,
) -> Result<Move<'a>, ApiError> {
    let secrets = chosen(scanner, &sources, places, (salt, &ctx.space()?.id))?;
    if secrets.len() > 1 && matches!(target, MoveTarget::Vault { .. }) {
        return Err(ApiError::invalid(
            "mỗi mục trong két giữ một giá trị. Hãy cất từng giá trị một",
        ));
    }
    let values: Vec<&str> = secrets.iter().map(|one| one.value.as_str()).collect();
    let users = users(&sources, &values);
    let mut work = Move {
        ctx,
        names: names(&sources),
        kept: kept(ctx, &sources)?,
        scanner,
        sources,
        undo: Undo::new(ctx.space()?.id.clone()),
        moved: vec![],
        left: BTreeSet::new(),
    };
    work.undo.keys = secrets.iter().flat_map(|one| one.keys.clone()).collect();
    for (secret, users) in secrets.iter().zip(&users) {
        match target {
            MoveTarget::Variable => work.keep_in_variable(secret, users)?,
            MoveTarget::Vault { name, domains } => {
                let key = key.ok_or_else(|| ApiError::internal("thiếu khóa của két"))?;
                work.keep_in_vault(secret, users, key, name, domains)?;
            }
        }
    }
    Ok(work)
}
