//! Granting a role. The rule: nobody can give what they do not have. The one exception is a team's
//! member manager handing a workspace to someone else, and that is marked separately in the audit
//! log.

use rusqlite::params;

use crate::{
    Access, Act, Acts, Caller, Denied, allowed,
    path::{On, Path},
    roles::{Grant, caps},
};

pub struct Gift<'a> {
    pub holder: &'a str,
    pub scope: &'a str,
    pub place: &'a str,
    pub root: &'a str,
    pub role: &'a str,
    pub party: Option<&'a str>,
}

#[derive(Debug, PartialEq)]
pub enum Refused {
    Denied(Denied),
    NoSuchRole,
    MoreThanYours,
    OtherParty,
}

impl From<rusqlite::Error> for Refused {
    fn from(error: rusqlite::Error) -> Self {
        Self::Denied(error.into())
    }
}

impl Access<'_> {
    /// True when this handed over a workspace beyond the granter's own rights.
    pub fn give(&self, who: &Caller, gift: &Gift) -> Result<bool, Refused> {
        let on = match gift.scope {
            "team" => On::Team(gift.place),
            "workspace" => On::Workspace(gift.place),
            "root" => On::Item(gift.place, gift.root),
            _ => On::Server,
        };
        let path = self.path(on)?.ok_or(Refused::Denied(Denied::Hidden))?;
        let mine = allowed(who, &path);
        let need = match (gift.scope, gift.role) {
            // An Admin cannot grant themselves a role that reaches the content or secrets of a
            // whole team.
            ("server" | "org", _) | ("team", "teamManager" | "securityManager") => {
                Act::ServerSettings
            }
            ("team", _) => Act::TeamMembers,
            ("workspace", _) => Act::Members,
            _ => Act::Share,
        };
        if !mine.has(need) {
            return Err(Refused::Denied(if mine.has(Act::See) {
                Denied::Forbidden
            } else {
                Denied::Hidden
            }));
        }
        if gift.scope != "team" {
            let space = path.workspace.as_ref();
            let kind = path.root.as_ref().map(|r| r.1.as_str());
            // Refuse a role that grants nothing here: a harmless leftover row would turn harmful
            // the day the workspace changes type.
            if caps(gift.scope, gift.role, space, kind, path.root.is_some()) == Acts::NONE {
                return Err(Refused::NoSuchRole);
            }
        }
        let own = who.grants.iter().find(|g| {
            g.scope == "workspace" && g.place == gift.place && g.role.starts_with("partner")
        });
        let member = path.team.as_ref().is_some_and(|t| who.teams.contains(t));
        if let Some(own) = own
            && !member
            && own.party.as_deref() != gift.party
        {
            return Err(Refused::OtherParty);
        }
        let takeover = gift.scope != "team" && self.grows(who, gift, &path)?;
        self.db.execute(
            "INSERT OR IGNORE INTO role_grant (holder, scope, place, root, role, party, owner, at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                gift.holder,
                gift.scope,
                gift.place,
                gift.root,
                gift.role,
                gift.party,
                who.account,
                self.now
            ],
        )?;
        Ok(takeover)
    }

    /// Whether this role gives something the granter lacks. That is refused, except for a team's
    /// member manager handing over a workspace.
    fn grows(&self, who: &Caller, gift: &Gift, path: &Path) -> Result<bool, Refused> {
        let holder = Caller::holding(vec![Grant {
            scope: gift.scope.into(),
            place: gift.place.into(),
            root: gift.root.into(),
            role: gift.role.into(),
            party: None,
        }]);
        let roots: Vec<Option<(String, String)>> = if path.root.is_some() {
            vec![path.root.clone()]
        } else {
            [
                None,
                Some("collection"),
                Some("secret"),
                Some("flow"),
                Some("networkFolder"),
            ]
            .into_iter()
            .map(|kind| kind.map(|kind| (String::new(), kind.to_owned())))
            .collect()
        };
        let mut takeover = false;
        for root in roots {
            let at = Path {
                root,
                ..path.clone()
            };
            if allowed(&holder, &at).without(allowed(who, &at)) == Acts::NONE {
                continue;
            }
            let team = match &path.team {
                Some(team) if gift.scope == "workspace" => self.path(On::Team(team))?,
                _ => None,
            };
            if !team.is_some_and(|team| allowed(who, &team).has(Act::TeamMembers)) {
                return Err(Refused::MoreThanYours);
            }
            takeover = true;
        }
        Ok(takeover)
    }
}
