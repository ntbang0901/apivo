//! Bảng vai trò. Mọi luật nằm ở đây, trong các hàm thuần.

use serde::Deserialize;

use crate::{
    Act::{self, *},
    Acts, Caller,
    acts::{HARMLESS, LEAD, PUBLIC, READ, SECRET, WRITE},
    path::{Path, Space},
};

/// Giới hạn của một khóa. Trường lạ thì từ chối: một giới hạn bản này chưa biết không được thành không
/// giới hạn.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Limits {
    pub acts: Option<String>,
    pub workspace: Option<String>,
    pub root: Option<String>,
    /// Được quản lý khóa khác của cùng tài khoản.
    pub keys: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct Grant {
    pub scope: String,
    pub place: String,
    pub root: String,
    pub role: String,
    pub party: Option<String>,
}

/// Người này được làm gì ở chỗ này. Vai trò chỉ cộng thêm quyền; các lớp sau chỉ bớt đi.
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
    // Secret không bao giờ theo vai trò của workspace: phải được cấp riêng, hoặc là Security Manager.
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
        // Hai workspace chép từ một mẫu có thể chứa cùng ID, nên phải so cả workspace.
        "root" => {
            is(workspace)
                && !(path.policy.block_guests && grant.role == "guestViewer")
                && path.root.as_ref().is_some_and(|r| r.0 == grant.root)
        }
        _ => false,
    }
}

/// Thêm vai trò mới là thêm một dòng ở đây, không đổi bảng dữ liệu.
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
        // Admin lo người và cài đặt. Nội dung workspace kín thì không đọc được, chỉ thấy là có.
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

/// Trần của một giới hạn `acts`.
fn acts_of(limit: Option<&str>) -> Acts {
    match limit {
        None => Acts::ALL,
        Some("read") => HARMLESS,
        Some("run") => HARMLESS.or(Acts::of(&[Run])),
        // Khóa trong pipeline mà bị lộ thì không được dùng để mời người hay mở ra ngoài.
        // Đọc được mọi thứ khóa chỉ đọc đọc được, kẻo khóa ghi không sinh nổi một khóa đọc.
        Some("write") => WRITE
            .or(Acts::of(&[UseSecret, Audit]))
            .without(Acts::of(&[Share, Publish])),
        Some("backup") => Acts::of(&[Backup]),
        // Giới hạn mà bản này chưa biết thì coi như không cho gì.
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

/// Giới hạn `child` có nằm trọn trong `parent` không, để khóa này không sinh ra khóa rộng hơn nó.
pub fn narrower(child: &Limits, parent: &Limits) -> bool {
    let inside =
        |wanted: &Option<String>, given: &Option<String>| wanted.is_none() || wanted == given;
    acts_of(child.acts.as_deref()).without(acts_of(parent.acts.as_deref())) == Acts::NONE
        && inside(&parent.workspace, &child.workspace)
        && inside(&parent.root, &child.root)
}
