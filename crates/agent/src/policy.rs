//! What a connection may do, and when the person is asked first.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// How far a connection may go. Ordered from the least.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Access {
    #[default]
    Read,
    /// Ask before changes.
    Ask,
    /// Apply edits without asking. Sends that change data are still asked.
    Edit,
}

impl Access {
    pub fn name(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Ask => "ask",
            Self::Edit => "edit",
        }
    }

    pub fn read(name: &str) -> Option<Self> {
        match name {
            "read" => Some(Self::Read),
            "ask" => Some(Self::Ask),
            "edit" => Some(Self::Edit),
            _ => None,
        }
    }
}

/// The `agents` key of the workspace file: a ceiling for the whole team. It only ever tightens.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ceiling {
    pub access: Option<Access>,
    pub hosts: Option<Vec<String>>,
    pub methods: Option<Vec<String>>,
}

impl Ceiling {
    /// A part that cannot be read is taken as the strictest, never as absent.
    pub fn read(value: Option<&Value>) -> Self {
        let strict = Self {
            access: Some(Access::Read),
            ..Self::default()
        };
        let Some(value) = value else {
            return Self::default();
        };
        let Some(fields) = value.as_object() else {
            return strict;
        };
        let mut broken = false;
        let mut words = |name: &str| {
            let value = fields.get(name)?;
            let list = value.as_array().and_then(|list| {
                list.iter()
                    .map(|one| Some(one.as_str()?.trim().to_owned()))
                    .collect::<Option<Vec<_>>>()
            });
            broken |= list.is_none();
            list
        };
        let hosts = words("hosts");
        let methods = words("methods");
        let access = fields.get("access").map(|value| {
            value
                .as_str()
                .and_then(Access::read)
                .unwrap_or(Access::Read)
        });
        match broken {
            true => strict,
            false => Self {
                access,
                hosts,
                methods,
            },
        }
    }

    pub fn cap(&self, level: Access) -> Access {
        self.access.map_or(level, |ceiling| ceiling.min(level))
    }

    /// `host` without its port. `*.shop.vn` covers every name below `shop.vn`.
    pub fn lets_host(&self, host: &str) -> bool {
        let host = host.to_ascii_lowercase();
        let covers = |rule: &String| {
            let rule = rule.to_ascii_lowercase();
            match rule.strip_prefix('*') {
                Some(end) => end.starts_with('.') && host.ends_with(end),
                None => host == rule,
            }
        };
        self.hosts
            .as_ref()
            .is_none_or(|rules| rules.iter().any(covers))
    }

    pub fn lets_method(&self, method: &str) -> bool {
        let same = |one: &String| one.eq_ignore_ascii_case(method);
        self.methods
            .as_ref()
            .is_none_or(|list| list.iter().any(same))
    }
}

/// Something an agent wants to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    Read,
    /// Edit content, create, move, or move to the trash.
    Change,
    /// Change an address, authorization, proxy or certificate check.
    Sensitive,
    /// `known` means the person has sent to this address before.
    Send {
        safe: bool,
        known: bool,
    },
    /// A secret going to an address the person never sent it to.
    NewPair,
    Setting,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Go,
    /// Ask, and offer to allow the same for the rest of the turn.
    AskForTurn,
    AskEveryTime,
    /// Ask in the app only: a client could be set to answer by itself.
    AskInApp,
    Never,
}

pub fn decide(access: Access, deed: Deed) -> Verdict {
    match (deed, access) {
        (Deed::Read, _) => Verdict::Go,
        (_, Access::Read) => Verdict::Never,
        (Deed::Change, Access::Ask) => Verdict::AskForTurn,
        (Deed::Change, Access::Edit) => Verdict::Go,
        (Deed::Sensitive, _) => Verdict::AskEveryTime,
        (
            Deed::Send {
                safe: true,
                known: true,
            },
            _,
        ) => Verdict::Go,
        (Deed::Send { .. }, _) => Verdict::AskForTurn,
        (Deed::NewPair | Deed::Setting, _) => Verdict::AskInApp,
    }
}

/// Methods that change nothing on a server that follows HTTP.
pub fn is_safe(method: &str) -> bool {
    ["GET", "HEAD", "OPTIONS"]
        .iter()
        .any(|safe| method.eq_ignore_ascii_case(safe))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_table_of_permissions() {
        use Verdict::{AskEveryTime, AskForTurn, AskInApp, Go, Never};
        let send = |safe, known| Deed::Send { safe, known };
        for (deed, expected) in [
            (Deed::Read, [Go, Go, Go]),
            (Deed::Change, [Never, AskForTurn, Go]),
            (Deed::Sensitive, [Never, AskEveryTime, AskEveryTime]),
            (send(true, true), [Never, Go, Go]),
            (send(true, false), [Never, AskForTurn, AskForTurn]),
            (send(false, true), [Never, AskForTurn, AskForTurn]),
            (Deed::NewPair, [Never, AskInApp, AskInApp]),
            (Deed::Setting, [Never, AskInApp, AskInApp]),
        ] {
            let got = [Access::Read, Access::Ask, Access::Edit].map(|level| decide(level, deed));
            assert_eq!(got, expected, "{deed:?}");
        }
    }

    #[test]
    fn the_workspace_file_only_tightens() {
        let free = Ceiling::read(None);
        assert_eq!(free.cap(Access::Edit), Access::Edit);
        assert!(free.lets_host("any.where") && free.lets_method("DELETE"));
        let team = Ceiling::read(Some(&json!({
            "access": "ask", "hosts": ["api.shop.vn", "*.staging.shop.vn"], "methods": ["GET", "post"],
        })));
        assert_eq!(team.cap(Access::Edit), Access::Ask);
        assert_eq!(team.cap(Access::Read), Access::Read);
        assert!(team.lets_host("API.shop.vn") && team.lets_host("a.staging.shop.vn"));
        assert!(!team.lets_host("staging.shop.vn") && !team.lets_host("evil-api.shop.vn"));
        assert!(team.lets_method("POST") && !team.lets_method("DELETE"));
        for broken in [
            json!("all"),
            json!({ "access": 7 }),
            json!({ "hosts": "a.vn" }),
        ] {
            assert_eq!(Ceiling::read(Some(&broken)).cap(Access::Edit), Access::Read);
        }
    }
}
