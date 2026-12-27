//! Chỗ duy nhất trả lời "ai được làm gì".
//!
//! Hàm nào đọc hay ghi nội dung đều đòi một [`Pass`], mà ngoài crate này không ai dựng được `Pass`.
//! Trình biên dịch nhờ đó bắt chỗ quên hỏi quyền.

mod acts;
mod give;
mod path;
mod roles;

use std::{
    collections::{HashMap, HashSet},
    marker::PhantomData,
};

use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};

pub use acts::{Act, Acts, Need, need};
pub use give::{Gift, Refused};
pub use path::{On, Path, Policy, Space};
pub use roles::{Limits, allowed, narrower};

use roles::Grant;

pub struct Access<'a> {
    pub db: &'a Connection,
    /// Mili giây từ 1970.
    pub now: i64,
}

/// Người gọi, sau khi đã nhận ra khóa. Không có hàm nào nhận ID người dạng chữ.
#[derive(Clone, Debug)]
pub struct Caller {
    pub account: String,
    pub credential: String,
    pub limits: Limits,
    grants: Vec<Grant>,
    /// Nhóm của người này, kèm việc họ có lo nhóm đó không.
    crowds: HashMap<String, bool>,
    teams: HashSet<String>,
}

impl Caller {
    /// Người chưa đăng nhập.
    pub fn stranger() -> Self {
        Self::holding(Vec::new())
    }

    fn holding(grants: Vec<Grant>) -> Self {
        Self {
            account: String::new(),
            credential: String::new(),
            limits: Limits::default(),
            grants,
            crowds: HashMap::new(),
            teams: HashSet::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Denied {
    /// 401
    Unknown,
    /// 404: không cho biết là có.
    Hidden,
    /// 403
    Forbidden,
    /// Không đọc được bảng quyền. Coi như không có quyền.
    Broken(String),
}

impl From<rusqlite::Error> for Denied {
    fn from(error: rusqlite::Error) -> Self {
        Self::Broken(error.to_string())
    }
}

/// Bằng chứng đã hỏi quyền.
pub struct Pass<N: Need> {
    pub path: Path,
    pub actor: String,
    pub credential: String,
    whole: bool,
    need: PhantomData<N>,
}

impl<N: Need> Pass<N> {
    fn new(who: &Caller, path: Path, whole: bool) -> Self {
        Self {
            path,
            actor: who.account.clone(),
            credential: who.credential.clone(),
            whole,
            need: PhantomData,
        }
    }

    /// Sai khi người này chỉ vào được nhờ quyền trên vài phần tử, nên không được biết tên workspace.
    pub fn whole(&self) -> bool {
        self.whole
    }
}

impl Access<'_> {
    /// Từ SHA-256 của token. Mã đặt lại mật khẩu, lời mời và các loại khác không phải khóa để gọi.
    pub fn identify(&self, hash: &[u8]) -> Result<Caller, Denied> {
        let row = self
            .db
            .prepare_cached(
                "SELECT c.id, c.account, c.limits FROM credential c
                 JOIN account a ON a.id = c.account
                 WHERE c.hash = ?1 AND c.kind IN ('session', 'short', 'key')
                   AND c.revoked_at IS NULL AND c.off_at IS NULL
                   AND (c.expires_at IS NULL OR c.expires_at > ?2)
                   AND a.state = 'active' AND (a.expires_at IS NULL OR a.expires_at > ?2)",
            )?
            .query_row(params![hash, self.now], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })
            .optional()?;
        let (credential, account, limits) = row.ok_or(Denied::Unknown)?;
        // Không đọc được giới hạn của khóa thì khóa không dùng được, chứ không phải không có giới hạn.
        let limits = serde_json::from_str(&limits).map_err(|_| Denied::Unknown)?;
        Ok(self.load(account, credential, limits)?)
    }

    fn load(
        &self,
        account: String,
        credential: String,
        limits: Limits,
    ) -> rusqlite::Result<Caller> {
        let crowds: HashMap<String, bool> = self
            .db
            .prepare_cached("SELECT crowd, manages FROM crowd_member WHERE account = ?1")?
            .query_map([&account], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut grants = vec![];
        let mut query = self.db.prepare_cached(
            "SELECT scope, place, root, role, party FROM role_grant
             WHERE holder = ?1 AND (expires_at IS NULL OR expires_at > ?2)",
        )?;
        for holder in crowds.keys().chain([&account]) {
            let rows = query.query_map(params![holder, self.now], |r| {
                Ok(Grant {
                    scope: r.get(0)?,
                    place: r.get(1)?,
                    root: r.get(2)?,
                    role: r.get(3)?,
                    party: r.get(4)?,
                })
            })?;
            for row in rows {
                grants.push(row?);
            }
        }
        // Khách và đối tác không phải thành viên, nên không được hưởng phần "cả team đều xem được".
        let teams = grants
            .iter()
            .filter(|g| g.scope == "team" && g.role != "guest" && g.role != "partner")
            .map(|g| g.place.clone())
            .collect();
        Ok(Caller {
            account,
            credential,
            limits,
            grants,
            crowds,
            teams,
        })
    }

    /// Hàm duy nhất cho phép một việc.
    pub fn check<N: Need>(&self, who: &Caller, on: On) -> Result<Pass<N>, Denied> {
        self.decide(who, self.path(on)?)
    }

    /// Như [`Access::check`], cho workspace đã bị xóa mà chưa dọn.
    pub fn check_removed<N: Need>(&self, who: &Caller, workspace: &str) -> Result<Pass<N>, Denied> {
        self.decide(who, self.path_of(On::Workspace(workspace), true)?)
    }

    fn decide<N: Need>(&self, who: &Caller, path: Option<Path>) -> Result<Pass<N>, Denied> {
        let path = path.ok_or(Denied::Hidden)?;
        let acts = allowed(who, &path);
        if acts.has(N::ACT) {
            Ok(Pass::new(who, path, true))
        } else if acts.has(Act::See) {
            Err(Denied::Forbidden)
        } else {
            Err(Denied::Hidden)
        }
    }

    /// Vào được một workspace: xem được cả workspace, hoặc có quyền trên ít nhất một phần tử ngoài
    /// cùng.
    pub fn enter(&self, who: &Caller, workspace: &str) -> Result<Pass<need::See>, Denied> {
        match self.check(who, On::Workspace(workspace)) {
            Err(Denied::Hidden | Denied::Forbidden) => {}
            other => return other,
        }
        let path = self.path(On::Workspace(workspace))?.ok_or(Denied::Hidden)?;
        // Tính cả phần tử đã xóa: người chỉ có quyền trên một collection vẫn phải nghe được lệnh xóa nó.
        let roots = self.roots(
            "SELECT id, kind FROM item WHERE workspace = ?1 AND parent IS NULL",
            workspace,
        )?;
        let any = roots.into_iter().any(|root| {
            let at = Path {
                root: Some(root),
                ..path.clone()
            };
            allowed(who, &at).has(Act::See)
        });
        if any {
            Ok(Pass::new(who, path, false))
        } else {
            Err(Denied::Hidden)
        }
    }

    fn roots(&self, sql: &str, workspace: &str) -> rusqlite::Result<Vec<(String, String)>> {
        self.db
            .prepare_cached(sql)?
            .query_map([workspace], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect()
    }

    /// Những phần tử ngoài cùng còn sống mà người này làm được việc `act`. Đọc lỗi thì trống.
    pub fn seen(&self, who: &Caller, workspace: &str, act: Act) -> HashSet<String> {
        let Ok(Some(path)) = self.path(On::Workspace(workspace)) else {
            return HashSet::new();
        };
        let roots = self.roots(
            "SELECT id, kind FROM item WHERE workspace = ?1 AND parent IS NULL AND deleted = 0",
            workspace,
        );
        roots
            .unwrap_or_default()
            .into_iter()
            .filter(|root| {
                let at = Path {
                    root: Some(root.clone()),
                    ..path.clone()
                };
                allowed(who, &at).has(act)
            })
            .map(|root| root.0)
            .collect()
    }

    /// Băm những dòng quyết định người này thấy gì ở workspace này. Không băm danh sách thấy được, kẻo
    /// mỗi lần ai đó tạo collection là mọi máy phải kéo lại từ đầu. Đọc lỗi thì trống.
    pub fn view(&self, who: &Caller, workspace: &str) -> String {
        let Ok(Some(path)) = self.path(On::Workspace(workspace)) else {
            return String::new();
        };
        let mut lines: Vec<String> = who
            .grants
            .iter()
            .filter(|g| match g.scope.as_str() {
                "server" => true,
                "org" => Some(&g.place) == path.org.as_ref(),
                "team" => Some(&g.place) == path.team.as_ref(),
                _ => g.place == workspace,
            })
            .map(|g| format!("{:?}", (&g.scope, &g.place, &g.root, &g.role, &g.party)))
            .collect();
        lines.sort_unstable();
        // Phần tử được cấp quyền riêng mà chui vào trong phần tử khác thì quyền đó hết tác dụng, còn
        // các dòng cấp vẫn y nguyên, nên phải băm cả chuyện nó còn ở ngoài cùng hay không.
        for grant in &who.grants {
            if grant.scope == "root" && grant.place == workspace {
                let nested = self.db.query_row(
                    "SELECT parent IS NOT NULL FROM item WHERE workspace = ?1 AND id = ?2",
                    [workspace, &grant.root],
                    |r| r.get::<_, bool>(0),
                );
                if nested == Ok(true) {
                    lines.push(format!("{:?}", ("nested", &grant.root)));
                }
            }
        }
        lines.push(format!(
            "{:?}",
            (&path.workspace, path.frozen, &path.policy, &who.limits)
        ));
        let hash = Sha256::digest(lines.join("\n").as_bytes());
        hash[..8].iter().map(|byte| format!("{byte:02x}")).collect()
    }

    /// Ai thấy ai trong một workspace có nhiều đối tác: đối tác chỉ thấy người cùng công ty và người
    /// trong team.
    pub fn people(&self, who: &Caller, workspace: &str) -> Result<HashSet<String>, Denied> {
        let mine = who
            .grants
            .iter()
            .find(|g| {
                g.scope == "workspace" && g.place == workspace && g.role.starts_with("partner")
            })
            .map(|g| g.party.clone());
        self.check::<need::See>(who, On::Workspace(workspace))?;
        let rows: Vec<(String, Option<String>, String)> = self
            .db
            .prepare_cached(
                "SELECT holder, party, role FROM role_grant
                 WHERE scope = 'workspace' AND place = ?1",
            )?
            .query_map([workspace], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows
            .into_iter()
            .filter(|(_, party, role)| match &mine {
                None => true,
                Some(own) => !role.starts_with("partner") || (own.is_some() && party == own),
            })
            .map(|row| row.0)
            .collect())
    }
}
