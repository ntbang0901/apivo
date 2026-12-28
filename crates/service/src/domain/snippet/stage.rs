use std::{collections::HashSet, sync::Arc};

use s1post_core::{Auth, Scope, Scopes, value_to_text};
use s1post_dynamic::expression::{Expression, Source};
use s1post_model::{
    Collection, Item, Listen, Node, RequestDef, Settings, substitute, variable_names,
};
use s1post_runner::{ItemOutcome, ItemReport, MASK, Redactor, VAULT_PREFIX};
use serde_json::Value;

use super::{
    login,
    marks::{Marks, Why},
    redact,
};
use crate::{
    ApiError,
    ctx::Ctx,
    domain::request::{Compose, plan::Plan, rehearse},
};

/// Nested variables reveal one layer per pass; beyond this the rest is left as is.
const PASSES: usize = 6;

/// A standalone request with auth and settings from its parents, and the variables it uses.
pub(super) struct Stage {
    pub plan: Plan,
    /// Levels merged, app settings not yet.
    pub settings: Settings,
    /// Has a pre-request script.
    pub scripted: bool,
    def: RequestDef,
    /// Why variables have no value.
    unfilled: Why,
}

/// What parents pass down.
#[derive(Clone, Default)]
struct Inherited {
    auth: Option<Auth>,
    settings: Settings,
    scripted: bool,
}

impl Stage {
    pub async fn new(ctx: &Ctx, compose: &Compose) -> Result<Self, ApiError> {
        let plan = Plan::new(ctx, compose).await?;
        let Collection {
            nodes,
            auth,
            settings,
            events,
            ..
        } = &plan.collection;
        let top = Inherited {
            auth: auth.clone(),
            settings: settings.clone(),
            scripted: has_script(events),
        };
        let (item, from) = find(nodes, &plan.target, top)
            .ok_or_else(|| ApiError::internal("the request just built was not found"))?;
        let mut def = item.request.clone();
        def.auth = def.auth.or(from.auth);
        Ok(Self {
            settings: from.settings,
            scripted: from.scripted,
            def,
            unfilled: Why::Missing,
            plan,
        })
    }

    /// Replaces every secret value with a placeholder.
    pub fn hide_secrets(&mut self, marks: &mut Marks) {
        let mut names = HashSet::new();
        redact::sensitive_variables(&self.def, &mut names);
        if let Some(auth) = &mut self.def.auth {
            login::hide(auth, marks, &mut names);
        }
        let Plan {
            environment,
            globals,
            variables,
            ..
        } = &mut self.plan;
        for scope in [environment, globals, variables] {
            for variable in &mut scope.values {
                let is_secret = variable.kind.as_deref() == Some("secret")
                    || names.contains(&variable.key)
                    || looks_secret(&variable.key, &variable.value);
                if is_secret {
                    variable.value = marks.variable(&variable.key, Why::Secret).into();
                }
            }
        }
        self.hide_expressions(&names, marks);
    }

    /// A function over a placeholder gives nonsense, and files or responses are often keys, so keep
    /// the whole expression.
    fn hide_expressions(&mut self, names: &HashSet<String>, marks: &mut Marks) {
        let Plan {
            environment,
            globals,
            variables,
            ..
        } = &mut self.plan;
        let find = |name: &str| {
            let scopes = [&*environment, &*variables, &*globals];
            let found = scopes.iter().find_map(|scope| scope.get(name));
            found.map(value_to_text)
        };
        let mut texts = variables_in(&self.def);
        for scope in [&*environment, &*variables, &*globals] {
            for variable in &scope.values {
                let text = value_to_text(&variable.value);
                texts.extend(variable_names(&text).map(str::to_owned));
            }
        }
        let mut hidden = vec![];
        for text in texts {
            let Some(Ok(expression)) = Expression::parse(&text) else {
                continue;
            };
            let reads_secret = |name: &str| {
                let value = format!("{{{{{name}}}}}");
                name.starts_with(VAULT_PREFIX)
                    || names.contains(name)
                    || marks.is_in(&substitute(&value, &find, &mut vec![]))
            };
            let is_outside = matches!(expression.source, Source::File(_) | Source::Response(_));
            if find(&text).is_none()
                && (is_outside || names.contains(&text) || expression.variables().any(reads_secret))
            {
                hidden.push(text);
            }
        }
        for text in hidden {
            globals.set(&text, marks.variable(&text, Why::Secret));
        }
    }

    /// Keeps every `{{variable}}`, dynamic ones included.
    pub fn keep_variables(&mut self, marks: &mut Marks) {
        self.unfilled = Why::Kept;
        self.plan.environment = Scope::default();
        self.plan.variables = Scope::default();
        self.plan.globals = Scope::default();
        self.mark_unfilled(&self.def.clone(), marks);
    }

    /// The request with all variables replaced; missing values carry placeholders.
    pub async fn fill(&mut self, ctx: &Ctx, marks: &mut Marks) -> Result<RequestDef, ApiError> {
        self.mark_method(marks);
        let mut left = PASSES;
        loop {
            let item = self.run(ctx, self.def.clone()).await?;
            let def = match &item.outcome {
                ItemOutcome::Preview { unsigned, .. } => unsigned.as_ref().clone(),
                // If it cannot be built the engine leaves the substituted copy.
                _ => RequestDef::from_value(&item.request).map_err(ApiError::internal)?,
            };
            left -= 1;
            if !self.mark_unfilled(&def, marks) || left == 0 {
                return Ok(def);
            }
        }
    }

    /// The engine uppercases the method, variable names left in it included, so mark variables
    /// before building.
    fn mark_method(&mut self, marks: &mut Marks) {
        let mut names = vec![];
        substitute(&self.def.method, &|_: &str| None, &mut names);
        let plan = &mut self.plan;
        for name in names {
            let scopes = [&plan.environment, &plan.variables, &plan.globals];
            let is_known = scopes
                .iter()
                .any(|scope| scope.values.iter().any(|variable| variable.key == name));
            if !is_known {
                let why = why(&name, self.unfilled);
                plan.globals.set(&name, marks.variable(&name, why));
            }
        }
    }

    /// Builds `def` with the engine without sending.
    pub async fn run(&mut self, ctx: &Ctx, def: RequestDef) -> Result<Arc<ItemReport>, ApiError> {
        self.plan.collection = self.collection(def);
        // Vault values are never in code, so there is no vault here.
        rehearse(ctx, &self.plan, None).await?.rehearsed()
    }

    fn collection(&self, request: RequestDef) -> Collection {
        let item = Item {
            id: Some(self.plan.target.clone()),
            name: self.plan.name.clone(),
            request,
            settings: self.settings.clone(),
            ..Item::default()
        };
        Collection {
            nodes: vec![Node::Item(Box::new(item))],
            variables: self.plan.variables.values.clone(),
            ..Collection::default()
        }
    }

    fn why(&self, name: &str) -> Why {
        why(name, self.unfilled)
    }

    /// `false` when `def` has no variable left.
    fn mark_unfilled(&mut self, def: &RequestDef, marks: &mut Marks) -> bool {
        let names = variables_in(def);
        for name in &names {
            let code = marks.variable(name, self.why(name));
            self.plan.globals.set(name, code);
        }
        !names.is_empty()
    }
}

/// A vault item is not among variables, but it is a secret rather than a missing variable.
fn why(name: &str, unfilled: Why) -> Why {
    match unfilled {
        Why::Missing if reads_vault(name) => Why::Secret,
        unfilled => unfilled,
    }
}

fn reads_vault(token: &str) -> bool {
    let is_item = |name: &str| name.starts_with(VAULT_PREFIX);
    let expression = Expression::parse(token).and_then(Result::ok);
    is_item(token) || expression.is_some_and(|expression| expression.variables().any(is_item))
}

fn variables_in(def: &RequestDef) -> Vec<String> {
    let mut names = vec![];
    def.resolve(&|_: &str| None, &mut names);
    names
}

fn find<'a>(nodes: &'a [Node], id: &str, from: Inherited) -> Option<(&'a Item, Inherited)> {
    nodes.iter().find_map(|node| match node {
        Node::Folder(folder) => {
            let below = Inherited {
                auth: folder.auth.clone().or_else(|| from.auth.clone()),
                settings: folder.settings.over(&from.settings),
                scripted: from.scripted || has_script(&folder.events),
            };
            find(&folder.nodes, id, below)
        }
        Node::Item(item) if item.id.as_deref() == Some(id) => {
            let own = Inherited {
                auth: from.auth.clone(),
                settings: item.settings.over(&from.settings),
                scripted: from.scripted || has_script(&item.events),
            };
            Some((item.as_ref(), own))
        }
        Node::Item(_) => None,
    })
}

fn has_script(events: &[s1post_model::Event]) -> bool {
    events.iter().any(|event| {
        event.listen == Listen::PreRequest && !event.disabled && !event.source.trim().is_empty()
    })
}

/// An ordinary variable whose whole value is a secret, by the app's usual rule. An address with a
/// key does not count: the key part is masked separately and the address must stay readable.
fn looks_secret(name: &str, value: &Value) -> bool {
    let mut redactor = Redactor::new();
    let one = std::iter::once((name, value.clone()));
    redactor.learn(&Scopes {
        globals: one.collect(),
        ..Scopes::default()
    });
    redactor.known(&value_to_text(value)) == MASK
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_variable_is_judged_by_its_own_name() {
        assert!(looks_secret("api_token", &"9f3a71c2d0e1".into()));
        let address = "https://a.test/?api_token=9f3a71c2d0e1";
        assert!(!looks_secret("base", &address.into()));
    }
}
