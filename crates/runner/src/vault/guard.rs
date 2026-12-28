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

/// Which parts of a request hold one item. Known from the template, so short values and values hashed
/// into a signature are not missed.
#[derive(Clone, Debug)]
pub(crate) struct Carried {
    secret: VaultSecret,
    /// Lowercased header names.
    headers: BTreeSet<String>,
    url: bool,
    body: bool,
    auth: bool,
}

/// Finds which items a template (not substituted) uses.
pub(crate) struct Tracer<'a> {
    pub variables: &'a Variables<'a>,
    pub taken: &'a Taken,
}

impl Tracer<'_> {
    /// Which items each part of `def` carries. `resolved` is it after substitution.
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

    /// Items in the token settings of `def`.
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
        // The name in the template may differ slightly from the vault's, so match the item taken.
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

/// Keeps vault values away from hosts that are not allowed.
pub(crate) struct HostGuard {
    pub released: Arc<Released>,
    pub carried: Vec<Carried>,
    /// Lowercased names of headers added by signing.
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
            "{} is not allowed to receive a vault secret, so {} was not sent along",
            machine(&request.url),
            names.join(", ")
        )))
    }
}

impl HostGuard {
    /// The host list is not compared, since the user may have just changed it mid-request.
    fn carried_of(&self, secret: &VaultSecret) -> Option<&Carried> {
        self.carried
            .iter()
            .find(|one| one.secret.name == secret.name && one.secret.value == secret.value)
    }

    fn is_carrier(&self, carried: Option<&Carried>, header: &str) -> bool {
        let Some(carried) = carried else { return false };
        carried.headers.contains(header)
            || carried.auth && self.signed.iter().any(|name| name == header)
            // Referer is the previous hop's address, and a signature may be right in it.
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

    /// An item in the token settings: any field of that step may contain it.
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

/// The host name to show, with the port when the URL has one.
pub(crate) fn machine(url: &WireUrl) -> String {
    url.host_header()
}

fn holds(finder: &Redactor, request: &Request) -> bool {
    // The part after # never goes on the network.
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
