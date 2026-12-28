//! Pick the authentication of the collection and of each request.

use std::collections::HashMap;

use s1post_store::{AuthDoc, Field};

use super::{Builder, scheme::kind};
use crate::model::{Need, Operation, Param, Place, Scheme, Security};

/// Authentication shared by the whole collection.
#[derive(Default)]
pub(super) struct Shared<'a> {
    pub auth: Option<AuthDoc>,
    /// Scheme names of the shared method. `None` means the collection sets nothing.
    way: Option<Vec<&'a str>>,
    /// Scopes the operations need, by scheme name.
    pub scopes: HashMap<&'a str, Vec<&'a str>>,
}

/// What a request still needs in order to authenticate.
#[derive(Default)]
pub(super) struct Access {
    /// `None` means it uses the collection's method.
    pub auth: Option<AuthDoc>,
    pub headers: Vec<Field>,
    pub params: Vec<Field>,
    /// Name, value, description.
    pub cookies: Vec<(String, String, String)>,
    /// Headers or params the auth method already fills, so the parameter list does not fill them again.
    pub covers: Vec<(Place, String)>,
}

impl Access {
    pub(super) fn has(&self, param: &Param) -> bool {
        self.covers.iter().any(|(place, name)| {
            *place == param.place
                && match place {
                    Place::Header => name.eq_ignore_ascii_case(param.name),
                    _ => name == param.name,
                }
        })
    }
}

impl<'a> Builder<'_, 'a> {
    /// Pick the shared method: the one declared at the top of the spec, else the one most operations use.
    pub(super) fn share_auth(&mut self) {
        let api = self.api;
        let securities = api
            .operations
            .iter()
            .filter_map(|one| one.security.as_ref());
        for need in securities.clone().chain(&api.security).flatten().flatten() {
            let known = self.shared.scopes.entry(need.scheme).or_default();
            for scope in &need.scopes {
                if !known.contains(scope) {
                    known.push(scope);
                }
            }
        }
        let mut found = api
            .security
            .as_ref()
            .filter(|ways| self.pick(ways).is_some());
        if found.is_none() {
            let mut counts: Vec<(Vec<&str>, &Security, usize)> = vec![];
            for security in securities {
                let Some(way) = self.pick(security) else {
                    continue;
                };
                let names = names(way);
                match counts.iter_mut().find(|(known, ..)| *known == names) {
                    Some((.., count)) => *count += 1,
                    None => counts.push((names, security, 1)),
                }
            }
            // `max_by_key` keeps the last of equals, while the first is the stable choice.
            let most = counts.iter().map(|(.., count)| *count).max();
            found = counts
                .iter()
                .find(|(.., count)| Some(*count) == most)
                .map(|(_, security, _)| *security);
        }
        let Some(security) = found else {
            if !api.schemes.is_empty() && api.operations.iter().all(|one| one.security.is_none()) {
                let names: Vec<&str> = api.schemes.iter().map(|one| one.name).collect();
                self.notes.add(
                    "",
                    format!(
                        "The spec declares the auth method {} but no request says it needs it. If the API \
                        requires it, set it in the Authorization settings of the collection",
                        names.join(", ")
                    ),
                );
            }
            return;
        };
        let access = self.access(security, "");
        self.shared.auth = access.auth.filter(|auth| auth.kind != "none");
        self.shared.way = self.pick(security).map(|way| names(way));
    }

    /// Webhooks and callbacks do not carry the API's key.
    pub(super) fn no_access(&self) -> Access {
        Access {
            auth: self.shared.auth.is_some().then(|| kind("none", [])),
            ..Access::default()
        }
    }

    pub(super) fn access_of(&mut self, operation: &Operation<'a>, id: &str) -> Access {
        let own = operation.security.as_ref();
        let Some(security) = own.or(self.api.security.as_ref()) else {
            return self.no_access();
        };
        let Some(way) = self.pick(security) else {
            if security.iter().any(|way| !way.is_empty()) {
                self.access(security, id);
            }
            return self.no_access();
        };
        let is_shared = self.shared.way.as_ref() == Some(&names(way));
        let mut access = self.access(security, id);
        if is_shared || access.auth == self.shared.auth {
            access.auth = None;
        } else if self.shared.auth.is_none() {
            access.auth = access.auth.filter(|auth| auth.kind != "none");
        }
        access
    }

    /// The first method the app can do completely. `None` means no auth is needed, or none can be done.
    fn pick<'w>(&self, ways: &'w Security<'a>) -> Option<&'w Vec<Need<'a>>> {
        let is_usable = |need: &Need| {
            let scheme = self.scheme(need.scheme);
            !matches!(
                scheme,
                None | Some(Scheme::ClientCertificate | Scheme::Unknown(_))
            )
        };
        let mut real = ways.iter().filter(|way| !way.is_empty());
        let mut again = real.clone();
        real.find(|way| way.iter().all(is_usable))
            .or_else(|| again.find(|way| way.iter().any(is_usable)))
    }

    fn scheme(&self, name: &str) -> Option<&Scheme<'a>> {
        let mut schemes = self.api.schemes.iter();
        schemes.find(|one| one.name == name).map(|one| &one.kind)
    }

    fn access(&mut self, security: &Security<'a>, id: &str) -> Access {
        let mut access = Access::default();
        let way = self.pick(security).cloned().unwrap_or_default();
        let chosen = names(&way).join(" + ");
        // Two methods that differ only in scopes share a name, listing them would not help the user choose.
        let mut others: Vec<String> = vec![];
        for one in security {
            let one = names(one).join(" + ");
            if !one.is_empty() && one != chosen && !others.contains(&one) {
                others.push(one);
            }
        }
        if !others.is_empty() && !way.is_empty() {
            self.notes.add(
                id,
                format!(
                    "There are several auth methods. Using {chosen}; also available: {}",
                    others.join(" or ")
                ),
            );
        }
        if way.is_empty() {
            for need in security.iter().flatten() {
                self.unsupported(need, id);
            }
        }
        // An API key can go in the header or params table, leaving the auth settings to another method.
        let is_key = |need: &&Need| matches!(self.scheme(need.scheme), Some(Scheme::ApiKey { .. }));
        let is_usable = |need: &&Need| {
            !matches!(
                self.scheme(need.scheme),
                None | Some(Scheme::ClientCertificate | Scheme::Unknown(_))
            )
        };
        let main = way
            .iter()
            .filter(is_usable)
            .find(|need| !is_key(need))
            .or_else(|| way.iter().find(is_key));
        let main = main.map(|need| need.scheme);
        let is_oauth = matches!(
            main.and_then(|name| self.scheme(name)),
            Some(Scheme::OAuth(_))
        );
        for need in &way {
            let Some(scheme) = self.scheme(need.scheme).cloned() else {
                self.unsupported(need, id);
                continue;
            };
            if let Scheme::ApiKey { name, place } = scheme {
                access.covers.push((place, name.to_owned()));
            }
            if Some(need.scheme) == main {
                access.auth = Some(self.auth(need.scheme, &scheme, &mut access));
                continue;
            }
            match scheme {
                Scheme::ApiKey { name, place } => {
                    let field = Field::new(name, self.key(need.scheme));
                    match place {
                        Place::Query => access.params.push(field),
                        Place::Cookie => self.cookie(name, need.scheme, &mut access),
                        _ => access.headers.push(field),
                    }
                }
                // Google splits two flows that get the same token into two methods that would have to be used together.
                Scheme::OAuth(_) if is_oauth => {}
                _ => self.unsupported(need, id),
            }
        }
        access
    }

    fn unsupported(&mut self, need: &Need<'a>, id: &str) {
        let name = need.scheme;
        let text = match self.scheme(name) {
            None => format!("Auth method {name} is not declared in the spec, so it was skipped"),
            Some(Scheme::ClientCertificate) => format!(
                "Auth method {name} uses a client certificate. Add the certificate in Settings \
                before sending"
            ),
            Some(Scheme::Unknown(kind)) => {
                format!(
                    "Auth method {name} has type {kind}, which the app does not support, so it was skipped"
                )
            }
            Some(_) => format!(
                "Auth method {name} has to be combined with another, add it to the request yourself"
            ),
        };
        self.notes.add(id, text);
    }
}

fn names<'a>(way: &[Need<'a>]) -> Vec<&'a str> {
    way.iter().map(|need| need.scheme).collect()
}
