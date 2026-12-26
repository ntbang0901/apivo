use std::{collections::HashMap, sync::Arc, time::Duration};

use s1post_core::{Scope, Scopes, Variable};
use s1post_model::Collection;
use s1post_runner::Redactor;
use s1post_store::{Doc, Scripts, StoreError, Tree, Workspace, collection_to_model, new_id};

use super::{Compose, Layers};
use crate::{ApiError, ctx::Ctx, domain::vault::Owner, values::Layer};

/// Mọi thứ engine cần để gửi một request.
///
/// Engine nhận cả collection chứ không riêng request, vì script được gọi các request khác bằng
/// `pm.execution.runRequest`.
pub(crate) struct Plan {
    pub collection: Collection,
    /// ID của request trong `collection`.
    pub target: String,
    pub name: String,
    pub environment: Scope,
    pub globals: Scope,
    /// Biến của collection, `id` trống khi request không nằm trong collection nào.
    pub variables: Scope,
    /// Giới hạn thời gian đặt riêng ở request hoặc cấp cha. `Some(None)` là không giới hạn.
    pub timeout: Option<Option<Duration>>,
    pub answers: HashMap<String, String>,
    /// ID của environment đang chọn.
    pub chosen: Option<String>,
    /// Nơi script ở đây xin phép dùng két.
    pub owner: Owner,
    /// Script của request lúc lưu lần cuối. `None` khi chưa lưu.
    pub saved_scripts: Option<Scripts>,
}

struct Source {
    tree: Tree,
    target: String,
    timeout: Option<u32>,
    layers: Layers,
    scripts: Option<Scripts>,
}

impl Plan {
    pub async fn new(ctx: &Ctx, compose: &Compose) -> Result<Self, ApiError> {
        let wanted = compose.clone();
        let source = ctx.files(move |files| Source::read(files, wanted)).await?;
        let mut collection = collection_to_model(&source.tree);
        let variables = match &source.layers.collection {
            Some(layer) => ctx.stack(std::slice::from_ref(layer))?,
            None => Scope::default(),
        };
        collection.variables = variables.values.clone();
        let environment = ctx.stack(&source.layers.environments)?;
        let mut globals = ctx.stack(std::slice::from_ref(&source.layers.globals))?;
        for (name, value) in compose.trials.iter().flatten() {
            let scopes = [&environment, &variables, &globals];
            if scopes.iter().all(|scope| scope.find(name).is_none()) {
                globals.values.push(Variable::new(name, value.as_str()));
            }
        }
        let owner = match &variables.id {
            Some(id) => Owner {
                id: id.clone(),
                name: collection.name.clone(),
                single: false,
            },
            None => Owner {
                id: compose.draft.clone().unwrap_or(source.target.clone()),
                name: compose.doc.name.clone(),
                single: true,
            },
        };
        Ok(Self {
            collection,
            target: source.target,
            name: compose.doc.name.clone(),
            environment,
            globals,
            variables,
            timeout: source
                .timeout
                .map(|millis| (millis > 0).then(|| Duration::from_millis(millis.into()))),
            answers: compose.answers.clone().unwrap_or_default(),
            chosen: compose.environment.clone(),
            owner,
            saved_scripts: source.scripts,
        })
    }

    /// Biết mọi bí mật mà request này dùng, tính tới lúc chưa chạy script.
    pub fn redactor(&self) -> Redactor {
        redactor(&self.collection, &self.scopes())
    }

    /// Các biến có trước khi chạy script.
    pub fn scopes(&self) -> Scopes {
        Scopes {
            environment: self.environment.clone(),
            globals: self.globals.clone(),
            collection: self.variables.clone(),
            ..Scopes::default()
        }
    }
}

/// Biết mọi bí mật có trong collection và các biến này.
pub(crate) fn redactor(collection: &Collection, scopes: &Scopes) -> Redactor {
    let mut redactor = Redactor::new();
    // Phải trước các biến, vì ở đây mới biết biến nào được dùng để đăng nhập.
    redactor.learn_collection(collection);
    redactor.learn(scopes);
    redactor
}

impl Source {
    fn read(files: &mut Workspace, compose: Compose) -> Result<Self, StoreError> {
        let saved = compose.item.filter(|id| files.get(id).is_ok());
        let home = match &saved {
            Some(id) => files.get(id)?.parent.clone(),
            None => compose.parent.filter(|id| files.get(id).is_ok()),
        };
        let scripts = saved
            .as_ref()
            .and_then(|id| match files.get(id).ok()?.doc.as_ref() {
                Doc::Request(doc) => Some(doc.scripts.clone()),
                _ => None,
            });
        let mut timeout = compose.doc.settings.timeout_ms;
        let line = home
            .as_deref()
            .map(|id| files.lineage(id))
            .unwrap_or_default();
        for entry in &line {
            let own = match entry.doc.as_ref() {
                Doc::Collection(doc) => doc.settings.timeout_ms,
                Doc::Folder(doc) => doc.settings.timeout_ms,
                Doc::Request(_) | Doc::Environment(_) | Doc::WebSocket(_) => None,
            };
            timeout = timeout.or(own);
        }
        let root = line.last().map(|entry| entry.id.clone());
        let target = saved.clone().unwrap_or_else(new_id);
        let doc = Arc::new(Doc::Request(Box::new(compose.doc)));
        let leaf = Tree {
            id: target.clone(),
            doc,
            children: vec![],
        };
        let (tree, collection) = match (root, home) {
            (Some(root), Some(home)) => {
                let mut tree = files.tree(&root)?;
                put(&mut tree, &home, leaf);
                (tree, Layer::read(files, &root))
            }
            _ => (leaf, None),
        };
        Ok(Self {
            tree,
            target,
            timeout,
            scripts,
            layers: Layers {
                environments: compose
                    .environment
                    .map(|id| Layer::environments(files, &id))
                    .unwrap_or_default(),
                collection,
                globals: Layer::globals(files),
            },
        })
    }
}

/// Đặt bản đang sửa vào đúng chỗ của bản đã lưu, hoặc vào cuối `home` khi chưa lưu.
fn put(tree: &mut Tree, home: &str, leaf: Tree) -> bool {
    if tree.id != home {
        // Chỉ một nhánh chứa `home` nên dừng ngay khi đặt xong.
        for child in &mut tree.children {
            if contains(child, home) {
                return put(child, home, leaf);
            }
        }
        return false;
    }
    match tree.children.iter_mut().find(|child| child.id == leaf.id) {
        Some(old) => *old = leaf,
        None => tree.children.push(leaf),
    }
    true
}

fn contains(tree: &Tree, id: &str) -> bool {
    tree.id == id || tree.children.iter().any(|child| contains(child, id))
}
