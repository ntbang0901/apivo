//! The role table. Every rule lives here, in pure functions.

use serde::Deserialize;

use crate::{
    Act::{self, *},
    Acts, Caller,
    acts::{HARMLESS, LEAD, PUBLIC, READ, SECRET, WRITE},
    path::{Path, Space},
};

/// Limits of a key. Unknown fields are rejected: a limit this version does not know must not turn
/// into no limit.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Limits {
    pub acts: Option<String>,
    pub workspace: Option<String>,
    pub root: Option<String>,
    /// May manage other keys of the same account.
    pub keys: bool,
    /// The key a short-lived token was traded for: the token is worth nothing once that key is not.
    pub from: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct Grant {
    pub scope: String,
    pub place: String,
    pub root: String,
    pub role: String,
    pub party: Option<String>,
}

/// What this person may do in this place. Roles only add rights; the later layers only take them
/// away.
pub fn allowed(who: &Caller, path: &Path) -> Acts {
    let mut acts = Acts::NONE;
    let space = path.workspace.as_ref();
    let kind = path.root.as_ref().map(|r| r.1.as_str());
    let in_root = path.root.is_some();
    for grant in &who.grants {
        if covers(grant, path) {
            acts = acts.or(caps(&grant.scope, &grant.role, space, kind, in_root));
        }
    }
    if let (Some(space), Some(team)) = (space, &path.team) {
        if space.audience == "team" && space.kind != "partner" && who.teams.contains(team) {
            acts = acts.or(caps(
                "workspace",
                &space.team_role,
                Some(space),
                kind,
                in_root,
            ));
        }
        if space.kind == "public" {
            acts = acts.or(PUBLIC);
        }
    }
    if let Some(crowd) = &path.crowd
        && who.crowds.get(crowd) == Some(&true)
    {
        acts = acts.or(Acts::of(&[See, Groups]));
    }
    // Secrets never follow a workspace role: they are granted separately, or held by a Security
    // Manager.
    if kind != Some("secret") {
        acts = acts.without(SECRET);
    }
    if path.policy.block_export && !acts.has(Settings) {
        acts = acts.without(Acts::of(&[Export]));
    }
    if path.frozen {
        acts = acts.and(HARMLESS);
    }
    acts.and(ceiling(&who.limits, path))
}

fn covers(grant: &Grant, path: &Path) -> bool {
    let is = |id: Option<&String>| id == Some(&grant.place);
    let workspace = path.workspace.as_ref().map(|s| &s.id);
    match grant.scope.as_str() {
        "server" => true,
        "org" => is(path.org.as_ref()),
        "team" => is(path.team.as_ref()),
        "workspace" => is(workspace),
        // Two workspaces copied from one template can hold the same IDs, so the workspace has to be
        // compared too.
        "root" => {
            is(workspace)
                && !(path.policy.block_guests && grant.role == "guestViewer")
                && path.root.as_ref().is_some_and(|r| r.0 == grant.root)
        }
        _ => false,
    }
}

/// A new role is one new line here, with no change to the data tables.
pub(crate) fn caps(
    scope: &str,
    role: &str,
    space: Option<&Space>,
    kind: Option<&str>,
    in_root: bool,
) -> Acts {
    let partner = space.is_some_and(|s| s.kind == "partner");
    let public = space.is_some_and(|s| s.kind == "public");
    let secret = kind == Some("secret");
    let of = |list: &[Act]| Acts::of(list);
    match (scope, role) {
        ("server", "superAdmin") => Acts::ALL,
        ("org", "orgManager") | ("team", "teamManager") => {
            Acts::ALL.without(of(&[ServerSettings, Backup, RevealSecret, UseSecret]))
        }
        // An Admin looks after people and settings. The content of a private workspace stays
        // unreadable; they only see that it exists.
        ("team", "admin") if in_root => Acts::NONE,
        ("team", "admin") if space.is_some() => of(&[See, Members]),
        ("team", "admin") => of(&[
            See,
            TeamMembers,
            TeamSettings,
            Keys,
            Audit,
            Groups,
            CreateWorkspace,
            ApprovePublic,
        ]),
        ("team", "developer") if space.is_none() => of(&[See, CreateWorkspace]),
        ("team", "communityManager") if public => LEAD.or(of(&[ApprovePublic])),
        ("team", "communityManager") if space.is_none() => of(&[See, ApprovePublic]),
        ("team", "securityManager") if secret => SECRET.or(of(&[See, Edit, Remove, Share])),
        ("team", "partnerManager") if partner => LEAD,
        ("team", "billing") if space.is_none() => of(&[See, Billing]),
        ("team", "governanceManager") if space.is_none() => of(&[See, Governance]),
        ("team", "catalogManager" | "networkManager") if space.is_none() => of(&[See, Catalog]),
        ("workspace", "admin") if secret => of(&[See, Edit, Remove, Share, ManageSecret]),
        ("workspace", "editor") if secret => of(&[See, Edit, Create, ManageSecret]),
        ("workspace", _) if secret => of(&[See]),
        ("workspace", "admin") => LEAD,
        ("workspace", "editor") => WRITE,
        ("workspace", "viewer") => READ,
        ("workspace", "partnerLead") if partner => READ.or(of(&[Members])),
        ("workspace", "partnerEditor") if partner => WRITE.without(of(&[Deploy, Publish, Share])),
        ("workspace", "partnerViewer") if partner => READ.without(of(&[Export, Fork])),
        ("root", "secretUser") if secret => of(&[See, UseSecret]),
        ("root", "secretReader") if secret => of(&[See, UseSecret, RevealSecret]),
        ("root", "secretOwner") if secret => SECRET.or(of(&[See, Edit, Remove, Share])),
        ("root", _) if secret => Acts::NONE,
        ("root", "editor") => WRITE.without(of(&[Create])),
        ("root", "viewer" | "robot") => READ,
        ("root", "runner") if kind == Some("flow") => of(&[See, Run]),
        ("root", "folderManager") if kind == Some("networkFolder") => {
            of(&[See, Read, Edit, Catalog])
        }
        ("root", "guestViewer") => of(&[See, Read, Run]),
        ("root", "link") => of(&[See, Read]),
        _ => Acts::NONE,
    }
}

/// Ceiling of an `acts` limit.
fn acts_of(limit: Option<&str>) -> Acts {
    match limit {
        None => Acts::ALL,
        Some("read") => HARMLESS,
        Some("run") => HARMLESS.or(Acts::of(&[Run])),
        // A pipeline key that leaks must not be able to invite people or open anything to the
        // outside. It reads everything a read-only key reads, or a write key could not create a
        // read key.
        Some("write") => WRITE
            .or(Acts::of(&[UseSecret, Audit]))
            .without(Acts::of(&[Share, Publish])),
        Some("backup") => Acts::of(&[Backup]),
        // A limit this version does not know allows nothing.
        Some(_) => Acts::NONE,
    }
}

fn ceiling(limits: &Limits, path: &Path) -> Acts {
    let outside = |wanted: &Option<String>, here: Option<&String>| {
        wanted.is_some() && wanted.as_ref() != here
    };
    if outside(&limits.workspace, path.workspace.as_ref().map(|s| &s.id))
        || outside(&limits.root, path.root.as_ref().map(|r| &r.0))
    {
        return Acts::NONE;
    }
    acts_of(limits.acts.as_deref())
}

/// Whether limit `child` lies entirely within `parent`, so a key cannot create a wider one.
pub fn narrower(child: &Limits, parent: &Limits) -> bool {
    let inside =
        |wanted: &Option<String>, given: &Option<String>| wanted.is_none() || wanted == given;
    acts_of(child.acts.as_deref()).without(acts_of(parent.acts.as_deref())) == Acts::NONE
        && inside(&parent.workspace, &child.workspace)
        && inside(&parent.root, &child.root)
}
