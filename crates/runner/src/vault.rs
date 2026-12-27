//! Két bí mật: lấy giá trị cho `{{vault:tên}}` và `pm.vault`, rồi giữ để giá trị chỉ tới những máy
//! được phép.

mod guard;
mod hosts;
mod shelf;

use std::{
    borrow::Cow,
    collections::BTreeMap,
    fmt,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use async_trait::async_trait;
use s1post_model::RequestDef;
use s1post_script::{Phase, VaultCall};
use serde_json::Value;

pub(crate) use guard::{Carried, HostGuard, Tracer, machine};
pub use hosts::{HostRule, allows};

use crate::{plan::ItemInfo, redact::Redactor};

/// `{{vault:tên}}` là một mục trong két.
pub const VAULT_PREFIX: &str = "vault:";

/// Két của máy, do nơi gọi đưa vào. Mỗi lần chạy có một bản riêng, nên nó nhớ được người dùng đã trả
/// lời gì trong lần chạy đó.
#[async_trait]
pub trait Vault: fmt::Debug + Send + Sync {
    /// Giá trị để đặt vào request. `None` khi không có mục dùng được tên này. Có thể chờ người dùng
    /// mở khóa. Lỗi là câu nói cho người dùng vì sao request không gửi được.
    async fn secret(&self, name: &str) -> Result<Option<VaultSecret>, String>;

    /// Những tên sắp được hỏi lần lượt, để nơi phải gọi mạng lấy trước chúng cùng lúc. Không hỏi ai và
    /// không báo lỗi: `secret` nói sau.
    async fn warm(&self, _names: &[String]) {}

    /// `pm.vault`. Có thể chờ người dùng cho phép. `Set` trả về mục vừa đặt, để giá trị đó cũng chỉ
    /// tới được những máy mà mục cho phép.
    async fn script(
        &self,
        asker: &ScriptAsker,
        call: VaultCall,
    ) -> Result<Option<VaultSecret>, String>;
}

/// Script đang đòi một thứ phải xin phép.
#[derive(Clone, Debug)]
pub struct ScriptAsker {
    pub item: Arc<ItemInfo>,
    pub phase: Phase,
    /// Tên collection, folder hoặc request chứa script.
    pub owner: String,
    pub source: Arc<str>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct VaultSecret {
    pub name: String,
    pub value: String,
    /// Trống là gửi tới đâu cũng được.
    pub hosts: Vec<HostRule>,
}

impl VaultSecret {
    /// `domains` như được lưu. Có dòng không đọc được thì báo lỗi, vì bỏ qua nó có thể làm danh sách
    /// thành trống, tức là gửi tới đâu cũng được.
    pub fn new(name: &str, value: String, domains: &[String]) -> Result<Self, String> {
        let rules = domains.iter().map(|domain| HostRule::parse(domain));
        let hosts = rules
            .collect::<Result<_, _>>()
            .map_err(|error| format!("\"{name}\" trong két: {error}"))?;
        Ok(Self {
            name: name.to_owned(),
            value,
            hosts,
        })
    }
}

/// Viết tay để giá trị không lọt vào log.
impl fmt::Debug for VaultSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VaultSecret")
            .field("name", &self.name)
            .field("hosts", &self.hosts)
            .finish_non_exhaustive()
    }
}

/// Những gì đã lấy từ két để xin token cho một request. Chúng không đi theo request đó, nên có danh sách
/// máy riêng để so: nơi cấp token.
#[derive(Clone, Default)]
pub struct LoginSecrets {
    pub(crate) items: Vec<VaultSecret>,
    /// Giá trị các hàm tính ra từ mục trong két.
    pub(crate) computed: Vec<String>,
}

/// Viết tay để giá trị không lọt vào log.
impl fmt::Debug for LoginSecrets {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LoginSecrets")
            .field("items", &self.items)
            .finish_non_exhaustive()
    }
}

/// Các giá trị đã lấy cho một request, theo tên mục.
pub(crate) type Taken = BTreeMap<String, Option<VaultSecret>>;

/// Mọi giá trị đã ra khỏi két trong lần chạy này. Script có thể chép chúng đi bất cứ đâu, nên phải
/// tìm lại được chúng trong mọi request về sau.
#[derive(Debug, Default)]
pub(crate) struct Released(Mutex<Known>);

#[derive(Debug, Default)]
struct Known {
    all: Redactor,
    secrets: Vec<(VaultSecret, Redactor)>,
}

impl Released {
    pub fn add(&self, secret: &VaultSecret) {
        let mut known = self.lock();
        if known.secrets.iter().any(|(old, _)| old == secret) {
            return;
        }
        known.all.hide_encoded(&secret.value);
        let mut finder = Redactor::new();
        finder.hide_encoded(&secret.value);
        // Danh sách máy vừa đổi thì chỉ bản mới có hiệu lực.
        known
            .secrets
            .retain(|(old, _)| old.name != secret.name || old.value != secret.value);
        known.secrets.push((secret.clone(), finder));
    }

    /// Giá trị một hàm tính ra từ mục trong két. Có hàm chỉ đổi cách viết, nên nó cũng phải giấu như
    /// chính bí mật.
    pub fn hide(&self, computed: &str) {
        self.lock().all.hide_encoded(computed);
    }

    /// Những mục mà giá trị của nó nằm đâu đó trong header của `def`.
    pub fn found_in(&self, def: &RequestDef) -> Vec<VaultSecret> {
        let known = self.lock();
        let holds = |finder: &Redactor| {
            let mut texts = def
                .headers
                .iter()
                .filter_map(|header| header.value.as_deref());
            texts.any(|text| matches!(finder.known(text), Cow::Owned(_)))
        };
        let found = known.secrets.iter().filter(|(_, finder)| holds(finder));
        found.map(|(secret, _)| secret.clone()).collect()
    }

    /// JSON của request để script và báo cáo đọc. Script chưa được phép thì không thấy giá trị.
    pub fn masked(&self, value: Value) -> Value {
        let known = self.lock();
        if known.secrets.is_empty() {
            return value;
        }
        known.all.known_value(value)
    }

    fn lock(&self) -> MutexGuard<'_, Known> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
