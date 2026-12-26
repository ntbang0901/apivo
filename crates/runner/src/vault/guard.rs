use std::{borrow::Cow, cell::RefCell, collections::BTreeSet, sync::Arc};

use s1post_core::{Part, Request, WireUrl};
use s1post_http::{Barred, Guard};
use s1post_model::{Lookup, RequestDef};

use super::{Released, Taken, VAULT_PREFIX, VaultSecret, allows};
use crate::redact::Redactor;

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

/// Dò xem từng phần của `def` (chưa thay biến) dùng những mục nào.
pub(crate) fn carried(def: &RequestDef, lookup: &dyn Lookup, taken: &Taken) -> Vec<Carried> {
    let mut found: Vec<Carried> = taken
        .values()
        .flatten()
        .map(|secret| Carried {
            secret: secret.clone(),
            headers: BTreeSet::new(),
            url: false,
            body: false,
            auth: false,
        })
        .collect();
    if found.is_empty() {
        return found;
    }
    let mut mark = |part: RequestDef, set: &mut dyn FnMut(&mut Carried)| {
        let names = names_in(&part, lookup);
        // Tên trong mẫu có thể gõ khác tên trong két đôi chút, nên phải so theo mục đã lấy ra.
        let used = |one: &Carried| {
            names
                .iter()
                .any(|name| matches!(taken.get(name), Some(Some(secret)) if *secret == one.secret))
        };
        for one in &mut found {
            if used(one) {
                set(one);
            }
        }
    };
    for header in def.headers.iter().filter(|header| !header.disabled) {
        let part = RequestDef {
            headers: vec![header.clone()],
            ..RequestDef::default()
        };
        let name = header.key.trim().to_lowercase();
        mark(part, &mut |one| {
            one.headers.insert(name.clone());
        });
    }
    let url = RequestDef {
        url: def.url.clone(),
        method: def.method.clone(),
        ..RequestDef::default()
    };
    mark(url, &mut |one| one.url = true);
    let body = RequestDef {
        body: def.body.clone(),
        ..RequestDef::default()
    };
    mark(body, &mut |one| one.body = true);
    let auth = RequestDef {
        auth: def.auth.clone(),
        ..RequestDef::default()
    };
    mark(auth, &mut |one| one.auth = true);
    found
}

fn names_in(part: &RequestDef, lookup: &dyn Lookup) -> BTreeSet<String> {
    let seen = RefCell::new(BTreeSet::new());
    let tracing = |name: &str| {
        if let Some(name) = name.strip_prefix(VAULT_PREFIX) {
            seen.borrow_mut().insert(name.to_owned());
        }
        lookup.get(name)
    };
    part.resolve(&tracing, &mut vec![]);
    seen.into_inner()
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
    fn is_used(&self) -> bool {
        self.url || self.body || self.auth || !self.headers.is_empty()
    }
}

/// Tên máy để hiện, kèm cổng khi URL có ghi.
fn machine(url: &WireUrl) -> String {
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
