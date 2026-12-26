use std::{borrow::Cow, collections::BTreeSet, sync::Arc};

use s1post_core::{Auth, Part, Request, WireUrl};
use s1post_http::{Barred, Guard};
use s1post_model::RequestDef;

use super::{Released, Taken, VaultSecret, allows};
use crate::{
    redact::Redactor,
    tokens::{keep_login, keep_sent},
    variables::Variables,
};

/// Một mục đang nằm ở những phần nào của request. Biết được từ mẫu, nên giá trị ngắn hay đã bị băm
/// thành chữ ký cũng không lọt.
#[derive(Clone, Debug)]
pub(crate) struct Carried {
    secret: VaultSecret,
    /// Tên header viết thường.
    headers: BTreeSet<String>,
    url: bool,
    body: bool,
    auth: bool,
}

/// Dò xem một mẫu (chưa thay biến) dùng những mục nào.
pub(crate) struct Tracer<'a> {
    pub variables: &'a Variables<'a>,
    pub taken: &'a Taken,
}

impl Tracer<'_> {
    /// Từng phần của `def` mang theo những mục nào. `resolved` là nó sau khi thay biến.
    pub fn carried(&self, def: &RequestDef, resolved: &RequestDef) -> Vec<Carried> {
        let mut found: Vec<Carried> = vec![];
        let mut mark = |part: RequestDef, set: &dyn Fn(&mut Carried)| {
            for secret in self.items_in(&part) {
                let at = found.iter().position(|one| one.secret == secret);
                let at = at.unwrap_or_else(|| {
                    found.push(Carried::nowhere(secret));
                    found.len() - 1
                });
                set(&mut found[at]);
            }
        };
        for header in def.headers.iter().filter(|header| !header.disabled) {
            let part = RequestDef {
                headers: vec![header.clone()],
                ..RequestDef::default()
            };
            let name = header.key.trim().to_lowercase();
            mark(part, &|one| {
                one.headers.insert(name.clone());
            });
        }
        let url = RequestDef {
            url: def.url.clone(),
            method: def.method.clone(),
            ..RequestDef::default()
        };
        mark(url, &|one| one.url = true);
        let body = RequestDef {
            body: def.body.clone(),
            ..RequestDef::default()
        };
        mark(body, &|one| one.body = true);
        if let (Some(auth), Some(resolved)) = (&def.auth, &resolved.auth) {
            mark(only(keep_sent(auth, resolved)), &|one| one.auth = true);
        }
        found
    }

    /// Các mục nằm trong cách xin token của `def`.
    pub fn in_login(&self, def: &RequestDef, resolved: &RequestDef) -> Vec<VaultSecret> {
        match (&def.auth, &resolved.auth) {
            (Some(auth), Some(resolved)) => self.items_in(&only(keep_login(auth, resolved))),
            _ => vec![],
        }
    }

    fn items_in(&self, part: &RequestDef) -> Vec<VaultSecret> {
        if self.taken.values().all(Option::is_none) {
            return vec![];
        }
        let mut found = vec![];
        // Tên trong mẫu có thể gõ khác tên trong két đôi chút, nên phải so theo mục đã lấy ra.
        for name in self.variables.items_in(part) {
            if let Some(Some(secret)) = self.taken.get(&name)
                && !found.contains(secret)
            {
                found.push(secret.clone());
            }
        }
        found
    }
}

fn only(auth: Auth) -> RequestDef {
    RequestDef {
        auth: Some(auth),
        ..RequestDef::default()
    }
}

/// Chặn giá trị trong két khỏi những máy không được phép.
pub(crate) struct HostGuard {
    pub released: Arc<Released>,
    pub carried: Vec<Carried>,
    /// Tên viết thường của các header do bước ký thêm vào.
    pub signed: Vec<String>,
}

impl Guard for HostGuard {
    fn check(&self, request: &mut Request, redirected: bool) -> Result<Option<String>, Barred> {
        let known = self.released.lock();
        let mut dropped = BTreeSet::new();
        for (secret, finder) in &known.secrets {
            if allows(&secret.hosts, &request.url) {
                continue;
            }
            let carried = self.carried_of(secret);
            let barred = Barred {
                secret: secret.name.clone(),
                host: machine(&request.url),
                redirected,
            };
            if !redirected {
                if carried.is_some_and(Carried::is_used) || holds(finder, request) {
                    return Err(barred);
                }
                continue;
            }
            let leaves: Vec<String> = request
                .headers
                .iter()
                .filter(|header| {
                    self.is_carrier(carried, &header.name.to_lowercase())
                        || is_found(finder, &header.value)
                        || is_found(finder, &header.name)
                })
                .map(|header| header.name.clone())
                .collect();
            for name in leaves {
                request.headers.remove(&name);
                dropped.insert(name);
            }
            let has_body = !request.body.is_empty() && carried.is_some_and(|one| one.body);
            if has_body || holds(finder, request) {
                return Err(barred);
            }
        }
        if dropped.is_empty() {
            return Ok(None);
        }
        let names: Vec<_> = dropped.into_iter().collect();
        Ok(Some(format!(
            "{} không được phép nhận bí mật trong két, nên không gửi kèm {}",
            machine(&request.url),
            names.join(", ")
        )))
    }
}

impl HostGuard {
    /// Không so danh sách máy, vì người dùng có thể vừa đổi nó trong lúc request đang chạy.
    fn carried_of(&self, secret: &VaultSecret) -> Option<&Carried> {
        self.carried
            .iter()
            .find(|one| one.secret.name == secret.name && one.secret.value == secret.value)
    }

    fn is_carrier(&self, carried: Option<&Carried>, header: &str) -> bool {
        let Some(carried) = carried else { return false };
        carried.headers.contains(header)
            || carried.auth && self.signed.iter().any(|name| name == header)
            // Referer là địa chỉ của lượt trước, và chữ ký có thể nằm ngay trong địa chỉ đó.
            || (carried.url || carried.auth) && header == "referer"
    }
}

impl Carried {
    pub fn secret(&self) -> &VaultSecret {
        &self.secret
    }

    fn nowhere(secret: VaultSecret) -> Self {
        Self {
            secret,
            headers: BTreeSet::new(),
            url: false,
            body: false,
            auth: false,
        }
    }

    /// Một mục nằm trong cách xin token: ô nào của bước đó cũng có thể chứa nó.
    pub fn anywhere(secret: VaultSecret) -> Self {
        Self {
            secret,
            headers: BTreeSet::from(["authorization".to_owned()]),
            url: true,
            body: true,
            auth: false,
        }
    }

    fn is_used(&self) -> bool {
        self.url || self.body || self.auth || !self.headers.is_empty()
    }
}

/// Tên máy để hiện, kèm cổng khi URL có ghi.
pub(crate) fn machine(url: &WireUrl) -> String {
    url.host_header()
}

fn holds(finder: &Redactor, request: &Request) -> bool {
    // Phần sau dấu # không đi ra mạng.
    let mut url = request.url.clone();
    url.fragment = None;
    let in_headers = request
        .headers
        .iter()
        .any(|header| is_found(finder, &header.value) || is_found(finder, &header.name));
    in_headers
        || is_found(finder, &url.to_string())
        || request.body.parts().iter().any(|part| match part {
            Part::Bytes(bytes) => match std::str::from_utf8(bytes) {
                Ok(text) => is_found(finder, text),
                Err(_) => finder.is_in(bytes),
            },
            Part::File { .. } => false,
        })
}

fn is_found(finder: &Redactor, text: &str) -> bool {
    matches!(finder.known(text), Cow::Owned(_))
}
