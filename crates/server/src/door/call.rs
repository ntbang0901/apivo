//! Một lượt gọi đã qua cửa. Việc nào đọc hay ghi nội dung thì nhận lại khóa và hỏi quyền lần nữa
//! ngay trong giao dịch của nó, kẻo quyền vừa bị gỡ vẫn lọt.

use std::{any::Any, net::IpAddr, sync::Arc};

use rusqlite::Connection;
use s1post_access::{Access, Caller, Need, On, Pass};

use super::{Target, error::Trouble};
use crate::{
    account::{self, Badge},
    app::App,
    data::Tx,
};

/// Chỗ lượt gọi này nhắm tới.
#[derive(Clone, Debug)]
pub struct Spot {
    pub target: Target,
    pub workspace: String,
    pub item: String,
    /// `{seq}` hay `{sha256}` ở cuối đường dẫn.
    pub last: String,
    pub team: Option<String>,
}

impl Spot {
    pub fn pass<N: Need>(&self, access: &Access, who: &Caller) -> Result<Pass<N>, Trouble> {
        let workspace = self.workspace.as_str();
        let pass = match self.target {
            Target::Server => access.check(who, On::Server),
            Target::Team => {
                let team = match &self.team {
                    Some(team) => team.clone(),
                    None => {
                        account::team_of(access.db, &who.account)?.ok_or_else(Trouble::not_found)?
                    }
                };
                access.check(who, On::Team(&team))
            }
            Target::Workspace => access.check(who, On::Workspace(workspace)),
            Target::Removed => access.check_removed(who, workspace),
            Target::Item => access.check(who, On::Item(workspace, &self.item)),
            Target::Inside => {
                // `enter` chỉ cho `Pass<See>`, nên đường loại này không đòi được việc gì hơn.
                let entered: Box<dyn Any> = Box::new(access.enter(who, workspace)?);
                return entered
                    .downcast::<Pass<N>>()
                    .map(|pass| *pass)
                    .map_err(|_| Trouble::Internal("đường loại Inside chỉ đi với See".into()));
            }
        };
        Ok(pass?)
    }
}

pub struct Call {
    pub app: Arc<App>,
    pub request_id: String,
    pub ip: IpAddr,
    /// Đường như lúc khai, ví dụ `/api/v1/workspaces/{ws}/push`.
    pub route: &'static str,
    pub spot: Spot,
    /// Trống ở đường không khóa.
    pub badge: Option<Badge>,
    pub(super) hash: [u8; 32],
}

impl Call {
    /// Đọc trong một giao dịch, với quyền của người gọi lúc này.
    pub async fn read<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Connection, &Access, &Caller) -> Result<T, Trouble> + Send + 'static,
    ) -> Result<T, Trouble> {
        let (hash, now) = (self.hash, self.app.clock.now());
        self.app
            .store
            .readers
            .read(move |db| {
                let access = Access { db, now };
                let who = access.identify(&hash)?;
                work(db, &access, &who)
            })
            .await
    }

    /// Ghi qua luồng ghi, với quyền hỏi trong chính giao dịch đó.
    pub async fn write<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Tx, &Access, &Caller) -> Result<T, Trouble> + Send + 'static,
    ) -> Result<T, Trouble> {
        let hash = self.hash;
        self.app
            .store
            .writer
            .run(move |tx| {
                let access = Access {
                    db: tx.db,
                    now: tx.now,
                };
                let who = access.identify(&hash)?;
                work(tx, &access, &who)
            })
            .await
    }

    fn badge(&self) -> Result<&Badge, Trouble> {
        self.badge.as_ref().ok_or_else(Trouble::unauthorized)
    }

    /// Việc chỉ làm được từ một phiên đăng nhập: khóa CI bị lộ không được đá chủ nhà ra khỏi máy.
    pub fn session_only(&self) -> Result<(), Trouble> {
        if self.badge()?.kind == "session" {
            return Ok(());
        }
        Err(Trouble::forbidden(
            "việc này phải làm từ một phiên đăng nhập, khóa API không làm được",
        ))
    }

    /// Việc nặng làm bằng phiên thì phải vừa nhập lại mật khẩu. Khóa API không phải xác nhận.
    pub fn confirmed(&self) -> Result<(), Trouble> {
        let badge = self.badge()?;
        if badge.kind == "session" && !badge.is_fresh(self.app.clock.now()) {
            return Err(Trouble::confirm("password"));
        }
        Ok(())
    }
}
