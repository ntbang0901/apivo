//! Thay biến cho một tài liệu không phải request HTTP, đi đúng đường của request: két, câu hỏi, hàm,
//! response của request khác.

use std::sync::Arc;

use s1post_core::{Auth, WireUrl};
use s1post_http::Barred;
use s1post_model::{Collection, Param, RequestDef};
use serde_json::{Map, Value};

use crate::{
    Listener, PlanError, RunOptions, Runner, VaultSecret, allows,
    item::Turn,
    plan::{self, Plan},
    run::start,
    vault::machine,
};

pub struct FilledDoc {
    /// Như tài liệu đưa vào, mọi chuỗi đã thay biến. Khóa và các giá trị khác giữ nguyên.
    pub doc: Value,
    /// Biến, mục trong két và câu hỏi không thay được. Chúng còn nguyên `{{tên}}` trong `doc`.
    pub missing: Vec<String>,
    pub items: Items,
}

/// Những mục trong két đã đưa giá trị vào, để không gửi chúng tới máy không được phép.
#[derive(Default)]
pub struct Items(pub(crate) Vec<VaultSecret>);

impl Items {
    pub(crate) fn new(items: Vec<VaultSecret>) -> Self {
        Self(items)
    }

    pub fn check(&self, url: &WireUrl) -> Result<(), Barred> {
        match self.0.iter().find(|secret| !allows(&secret.hosts, url)) {
            Some(secret) => Err(Barred {
                secret: secret.name.clone(),
                host: machine(url),
                redirected: false,
            }),
            None => Ok(()),
        }
    }
}

impl Runner {
    /// Thay biến trong mọi chuỗi của `doc` bằng những gì request được chọn ở `options` nhìn thấy. Khóa
    /// `auth` ở ngoài cùng được hiểu là cấu hình xác thực.
    pub async fn fill(
        &self,
        collection: &Collection,
        options: RunOptions,
        mut doc: Value,
        listener: Arc<dyn Listener>,
    ) -> Result<FilledDoc, String> {
        let plan = Plan::new(collection);
        let (order, _) =
            plan::select(&plan, &options.selection).map_err(|error| error.to_string())?;
        let at = *order.first().ok_or_else(|| PlanError::Empty.to_string())?;
        let session = self.session(plan, &options, listener);
        let step = &session.steps[at];
        let turn = Turn::alone(step, options.errand.clone());
        let def = carrier(&mut doc);
        let scopes = start(collection, options);
        let (filled, items) = session.substitute(step, turn, scopes, &def).await?;
        if !filled.failed.is_empty() {
            return Err(filled.failed.join("\n"));
        }
        put_back(&mut doc, filled.def);
        let mut missing = filled.missing;
        missing.extend(filled.unanswered);
        Ok(FilledDoc {
            doc,
            missing,
            items: Items(items),
        })
    }
}

/// Một request giả mang mọi chuỗi của `doc`, mỗi chuỗi là một header, để bước thay biến không phải
/// biết thêm kiểu dữ liệu nào.
pub(crate) fn carrier(doc: &mut Value) -> RequestDef {
    let mut headers = vec![];
    each_text(doc, &mut |text| {
        headers.push(Param {
            key: "x".into(),
            value: Some(text.clone()),
            ..Param::default()
        });
    });
    RequestDef {
        method: "GET".into(),
        headers,
        auth: doc.get("auth").and_then(auth_of),
        ..RequestDef::default()
    }
}

/// Đặt các chuỗi đã thay về đúng chỗ, theo đúng thứ tự đã lấy ra.
pub(crate) fn put_back(doc: &mut Value, filled: RequestDef) {
    let mut texts = filled.headers.into_iter().filter_map(|header| header.value);
    each_text(doc, &mut |text| {
        if let Some(filled) = texts.next() {
            *text = filled;
        }
    });
    if let (Some(auth), Some(Value::Object(typed))) = (filled.auth, doc.get_mut("auth")) {
        typed.extend(auth.params);
    }
}

fn auth_of(value: &Value) -> Option<Auth> {
    let typed: &Map<String, Value> = value.as_object()?;
    let mut auth = Auth::new(typed.get("type")?.as_str()?);
    auth.params = typed.clone();
    auth.params.remove("type");
    Some(auth)
}

/// Đi qua mọi chuỗi, trừ cấu hình xác thực ở ngoài cùng vì nó đi đường riêng.
fn each_text(doc: &mut Value, visit: &mut impl FnMut(&mut String)) {
    fn walk(value: &mut Value, visit: &mut impl FnMut(&mut String)) {
        match value {
            Value::String(text) => visit(text),
            Value::Array(items) => items.iter_mut().for_each(|item| walk(item, visit)),
            Value::Object(map) => map.values_mut().for_each(|item| walk(item, visit)),
            _ => {}
        }
    }
    let typed_auth = doc.get("auth").and_then(auth_of).is_some();
    match doc {
        Value::Object(map) => map
            .iter_mut()
            .filter(|(key, _)| !typed_auth || *key != "auth")
            .for_each(|(_, value)| walk(value, visit)),
        other => walk(other, visit),
    }
}
