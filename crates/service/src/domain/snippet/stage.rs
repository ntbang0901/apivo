use std::{collections::HashSet, sync::Arc};

use s1post_core::{Auth, Scope, Scopes, value_to_text};
use s1post_model::{Collection, Item, Listen, Node, RequestDef, Settings, substitute};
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

/// Biến lồng nhau lộ ra thêm một lớp sau mỗi lượt; quá ngần này thì để nguyên phần còn lại.
const PASSES: usize = 6;

/// Request đứng một mình, đã nhận xác thực và cài đặt từ các cấp cha, cùng các biến nó dùng.
pub(super) struct Stage {
    pub plan: Plan,
    /// Đã gộp các cấp, chưa gộp cài đặt chung của app.
    pub settings: Settings,
    /// Có script chạy trước khi gửi.
    pub scripted: bool,
    def: RequestDef,
    /// Lý do của những biến không có giá trị nào.
    unfilled: Why,
}

/// Những gì cấp cha truyền xuống.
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
            .ok_or_else(|| ApiError::internal("không thấy request vừa dựng"))?;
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

    /// Thay mọi giá trị bí mật bằng mã tạm.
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
    }

    /// Giữ nguyên mọi `{{biến}}`, kể cả biến động.
    pub fn keep_variables(&mut self, marks: &mut Marks) {
        self.unfilled = Why::Kept;
        self.plan.environment = Scope::default();
        self.plan.variables = Scope::default();
        self.plan.globals = Scope::default();
        self.mark_unfilled(&self.def.clone(), marks);
    }

    /// Request đã thay hết biến; chỗ không có giá trị thì mang mã tạm.
    pub async fn fill(&mut self, ctx: &Ctx, marks: &mut Marks) -> Result<RequestDef, ApiError> {
        self.mark_method(marks);
        let mut left = PASSES;
        loop {
            let item = self.run(ctx, self.def.clone()).await?;
            let def = match &item.outcome {
                ItemOutcome::Preview { unsigned, .. } => unsigned.as_ref().clone(),
                // Không dựng được thì engine để lại bản vừa thay biến.
                _ => RequestDef::from_value(&item.request).map_err(ApiError::internal)?,
            };
            left -= 1;
            if !self.mark_unfilled(&def, marks) || left == 0 {
                return Ok(def);
            }
        }
    }

    /// Engine viết hoa method kể cả tên biến còn sót trong đó, nên phải đánh dấu biến trước khi dựng.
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

    /// Dựng `def` bằng engine, không gửi đi đâu.
    pub async fn run(&mut self, ctx: &Ctx, def: RequestDef) -> Result<Arc<ItemReport>, ApiError> {
        self.plan.collection = self.collection(def);
        // Giá trị trong két không bao giờ nằm trong code, nên ở đây không có két.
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

    /// `false` khi `def` không còn biến nào.
    fn mark_unfilled(&mut self, def: &RequestDef, marks: &mut Marks) -> bool {
        let names = variables_in(def);
        for name in &names {
            let code = marks.variable(name, self.why(name));
            self.plan.globals.set(name, code);
        }
        !names.is_empty()
    }
}

/// Mục trong két không có trong các biến, nhưng nó là bí mật chứ không phải biến bị thiếu.
fn why(name: &str, unfilled: Why) -> Why {
    match unfilled {
        Why::Missing if name.starts_with(VAULT_PREFIX) => Why::Secret,
        unfilled => unfilled,
    }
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

/// Biến thường nhưng cả giá trị là một bí mật, theo cách nhận biết chung của app. Địa chỉ có kèm khóa thì
/// không tính: phần khóa trong đó được che riêng, còn địa chỉ thì người dùng vẫn cần đọc được.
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
