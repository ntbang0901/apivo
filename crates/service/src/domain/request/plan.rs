use std::{collections::HashMap, sync::Arc, time::Duration};

use s1post_core::{Scope, Scopes, Variable};
use s1post_model::Collection;
use s1post_runner::Redactor;
use s1post_store::{
    Doc, RequestDoc, Scripts, StoreError, Tree, Workspace, collection_to_model, new_id,
};

use super::{Compose, Layers, Place};
use crate::{ApiError, ctx::Ctx, domain::vault::Owner, values::Layer};

/// Everything the engine needs to send one request.
///
/// The engine takes the whole collection, not just the request, since scripts can call others with
/// `pm.execution.runRequest`.
pub(crate) struct Plan {
    pub collection: Collection,
    /// ID of the request in `collection`.
    pub target: String,
    pub name: String,
    pub environment: Scope,
    pub globals: Scope,
    /// Collection variables; `id` is empty when the request is in no collection.
    pub variables: Scope,
    /// Time limit set on the request or a parent. `Some(None)` means no limit.
    pub timeout: Option<Option<Duration>>,
    pub answers: HashMap<String, String>,
    /// ID of the selected environment.
    pub chosen: Option<String>,
    /// Where scripts here ask to use the vault.
    pub owner: Owner,
    /// The request's scripts as last saved. `None` when unsaved.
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
        let doc = Doc::Request(Box::new(compose.doc.clone()));
        Self::of(ctx, doc, &compose.place).await
    }

    /// Any item with an address: variables, auth and parent limits apply as to a request.
    pub async fn of(ctx: &Ctx, doc: Doc, place: &Place) -> Result<Self, ApiError> {
        let request = doc.as_request().ok_or_else(|| {
            ApiError::invalid("this document has no address to send or connect to")
        })?;
        Self::build(ctx, request, None, place).await
    }

    /// Like [`Plan::of`] but the item in the collection keeps the type of `doc`, so the engine
    /// calls it with that type's caller.
    pub async fn keeping(ctx: &Ctx, doc: Doc, place: &Place) -> Result<Self, ApiError> {
        let request = doc.as_request().ok_or_else(|| {
            ApiError::invalid("this document has no address to send or connect to")
        })?;
        Self::build(ctx, request, Some(doc), place).await
    }

    async fn build(
        ctx: &Ctx,
        request: RequestDoc,
        leaf: Option<Doc>,
        place: &Place,
    ) -> Result<Self, ApiError> {
        let name = request.name.clone();
        let wanted = place.clone();
        let source = ctx
            .files(move |files| Source::read(files, request, leaf, wanted))
            .await?;
        let mut collection = collection_to_model(&source.tree);
        let variables = match &source.layers.collection {
            Some(layer) => ctx.stack(std::slice::from_ref(layer))?,
            None => Scope::default(),
        };
        collection.variables = variables.values.clone();
        let environment = ctx.stack(&source.layers.environments)?;
        let mut globals = ctx.stack(std::slice::from_ref(&source.layers.globals))?;
        for (name, value) in place.trials.iter().flatten() {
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
                id: place.draft.clone().unwrap_or(source.target.clone()),
                name: name.clone(),
                single: true,
            },
        };
        Ok(Self {
            collection,
            target: source.target,
            name,
            environment,
            globals,
            variables,
            timeout: source
                .timeout
                .map(|millis| (millis > 0).then(|| Duration::from_millis(millis.into()))),
            answers: place.answers.clone().unwrap_or_default(),
            chosen: place.environment.clone(),
            owner,
            saved_scripts: source.scripts,
        })
    }

    /// Knows every secret this request uses, before any script runs.
    pub fn redactor(&self) -> Redactor {
        redactor(&self.collection, &self.scopes())
    }

    /// Variables before scripts run.
    pub fn scopes(&self) -> Scopes {
        Scopes {
            environment: self.environment.clone(),
            globals: self.globals.clone(),
            collection: self.variables.clone(),
            ..Scopes::default()
        }
    }
}

/// Knows every secret in the collection and these variables.
pub(crate) fn redactor(collection: &Collection, scopes: &Scopes) -> Redactor {
    let mut redactor = Redactor::new();
    // Must come before the variables, since this tells which variables are used to sign in.
    redactor.learn_collection(collection);
    redactor.learn(scopes);
    redactor
}

impl Source {
    fn read(
        files: &mut Workspace,
        doc: RequestDoc,
        leaf: Option<Doc>,
        place: Place,
    ) -> Result<Self, StoreError> {
        let saved = place.item.filter(|id| files.get(id).is_ok());
        let home = match &saved {
            Some(id) => files.get(id)?.parent.clone(),
            None => place.parent.filter(|id| files.get(id).is_ok()),
        };
        let scripts = saved
            .as_ref()
            .and_then(|id| match files.get(id).ok()?.doc.as_ref() {
                Doc::Request(doc) => Some(doc.scripts.clone()),
                _ => None,
            });
        let mut timeout = doc.settings.timeout_ms;
        let line = home
            .as_deref()
            .map(|id| files.lineage(id))
            .unwrap_or_default();
        for entry in &line {
            let own = match entry.doc.as_ref() {
                Doc::Collection(doc) => doc.settings.timeout_ms,
                Doc::Folder(doc) => doc.settings.timeout_ms,
                Doc::Request(_)
                | Doc::Environment(_)
                | Doc::Dataset(_)
                | Doc::WebSocket(_)
                | Doc::Grpc(_)
                | Doc::Mock(_) => None,
            };
            timeout = timeout.or(own);
        }
        let root = line.last().map(|entry| entry.id.clone());
        let target = saved.clone().unwrap_or_else(new_id);
        let doc = Arc::new(leaf.unwrap_or_else(|| Doc::Request(Box::new(doc))));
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
                environments: place
                    .environment
                    .map(|id| Layer::environments(files, &id))
                    .unwrap_or_default(),
                collection,
                globals: Layer::globals(files),
            },
        })
    }
}

/// Puts the edited version where the saved one is, or at the end of `home` when unsaved.
fn put(tree: &mut Tree, home: &str, leaf: Tree) -> bool {
    if tree.id != home {
        // Only one branch holds `home`, so stop once placed.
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
