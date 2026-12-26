//! Chọn cách xác thực cho collection và cho từng request.

use std::collections::HashMap;

use s1post_store::{AuthDoc, Field};

use super::{Builder, scheme::kind};
use crate::model::{Need, Operation, Param, Place, Scheme, Security};

/// Phần xác thực chung cho cả collection.
#[derive(Default)]
pub(super) struct Shared<'a> {
    pub auth: Option<AuthDoc>,
    /// Tên các scheme của cách chung. `None` là collection không đặt gì.
    way: Option<Vec<&'a str>>,
    /// Quyền mà các operation cần tới, theo tên scheme.
    pub scopes: HashMap<&'a str, Vec<&'a str>>,
}

/// Những gì một request cần thêm để được xác thực.
#[derive(Default)]
pub(super) struct Access {
    /// `None` là dùng cách chung của collection.
    pub auth: Option<AuthDoc>,
    pub headers: Vec<Field>,
    pub params: Vec<Field>,
    /// Tên, giá trị, mô tả.
    pub cookies: Vec<(String, String, String)>,
    /// Header hay param mà cách xác thực đã điền, nên không điền lần nữa từ danh sách tham số.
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
    /// Chọn cách dùng chung: cách ghi ở đầu đặc tả, không có thì cách mà nhiều operation dùng nhất.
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
            // `max_by_key` lấy cái cuối khi bằng nhau, mà cái đầu mới là cái ổn định.
            let most = counts.iter().map(|(.., count)| *count).max();
            found = counts
                .iter()
                .find(|(.., count)| Some(*count) == most)
                .map(|(_, security, _)| *security);
        }
        let Some(security) = found else {
            if !api.schemes.is_empty() && api.operations.iter().all(|one| one.security.is_none()) {
                let names: Vec<&str> = api.schemes.iter().map(|(name, _)| *name).collect();
                self.notes.add(
                    "",
                    format!(
                        "Đặc tả khai cách xác thực {} nhưng không nói request nào cần tới. Nếu API \
                         đòi, hãy đặt ở mục xác thực của collection",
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

    /// Webhook và callback không mang theo khóa của API.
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

    /// Cách đầu tiên mà app làm được trọn vẹn. `None` là không cần xác thực, hoặc không làm được cách nào.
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
        schemes
            .find(|(known, _)| *known == name)
            .map(|(_, one)| one)
    }

    fn access(&mut self, security: &Security<'a>, id: &str) -> Access {
        let mut access = Access::default();
        let way = self.pick(security).cloned().unwrap_or_default();
        let chosen = names(&way).join(" + ");
        // Hai cách chỉ khác nhau phạm vi thì cùng tên, kể ra không giúp người dùng chọn được gì.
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
                    "Có nhiều cách xác thực. Đang dùng {chosen}, ngoài ra còn {}",
                    others.join(" hoặc ")
                ),
            );
        }
        if way.is_empty() {
            for need in security.iter().flatten() {
                self.unsupported(need, id);
            }
        }
        // Khóa API đặt được ở bảng header và param, nên nhường mục xác thực cho cách khác.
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
                // Google tách hai đường lấy cùng một token thành hai cách phải dùng cùng lúc.
                Scheme::OAuth(_) if is_oauth => {}
                _ => self.unsupported(need, id),
            }
        }
        access
    }

    fn unsupported(&mut self, need: &Need<'a>, id: &str) {
        let name = need.scheme;
        let text = match self.scheme(name) {
            None => format!("Cách xác thực {name} không được khai trong đặc tả nên bị bỏ qua"),
            Some(Scheme::ClientCertificate) => format!(
                "Cách xác thực {name} dùng chứng chỉ của máy khách. Thêm chứng chỉ trong phần cài \
                 đặt trước khi gửi"
            ),
            Some(Scheme::Unknown(kind)) => {
                format!("Cách xác thực {name} thuộc kiểu {kind} mà app chưa biết nên bị bỏ qua")
            }
            Some(_) => format!("Cách xác thực {name} phải dùng cùng lúc, hãy tự thêm vào request"),
        };
        self.notes.add(id, text);
    }
}

fn names<'a>(way: &[Need<'a>]) -> Vec<&'a str> {
    way.iter().map(|need| need.scheme).collect()
}
