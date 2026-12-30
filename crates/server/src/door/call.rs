//! A call that got through the door. Whatever reads or writes content gets the key back and asks
//! for rights again inside its own transaction, so a right just removed cannot slip through.

use std::{any::Any, net::IpAddr, sync::Arc};

use apivo_access::{Access, Caller, Need, On, Pass};
use rusqlite::Connection;

use super::{Target, error::Trouble};
use crate::{
    account::{self, Badge},
    app::App,
    data::Tx,
};

/// What this call is aimed at.
#[derive(Clone, Debug)]
pub struct Spot {
    pub target: Target,
    pub workspace: String,
    pub item: String,
    /// `{seq}` or `{sha256}` at the end of the path.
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
                // `enter` only grants `Pass<See>`, so a route of this kind cannot ask for more.
                let entered: Box<dyn Any> = Box::new(access.enter(who, workspace)?);
                return entered
                    .downcast::<Pass<N>>()
                    .map(|pass| *pass)
                    .map_err(|_| {
                        Trouble::Internal("a route of the Inside kind only goes with See".into())
                    });
            }
        };
        Ok(pass?)
    }
}

pub struct Call {
    pub app: Arc<App>,
    pub request_id: String,
    pub ip: IpAddr,
    /// The route as declared, for example `/api/v1/workspaces/{ws}/push`.
    pub route: &'static str,
    pub spot: Spot,
    /// Empty on a route without a key.
    pub badge: Option<Badge>,
    pub(super) hash: [u8; 32],
}

impl Call {
    /// Reads in one transaction, with the caller's rights as of now.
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

    /// Writes through the writer thread, with rights asked in that same transaction.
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

    /// Things only a sign-in session may do: a leaked CI key must not be able to throw the owner
    /// out of their devices.
    pub fn session_only(&self) -> Result<(), Trouble> {
        if self.badge()?.kind == "session" {
            return Ok(());
        }
        Err(Trouble::forbidden(
            "this has to be done from a sign-in session; an API key cannot do it",
        ))
    }

    /// Changes to who can get in take a sign-in session with the password just entered: a leaked
    /// CI key must not be able to leave an account of its own behind.
    pub fn sensitive(&self) -> Result<(), Trouble> {
        self.session_only()?;
        self.confirmed()
    }

    /// Sensitive actions from a session need the password entered again recently. API keys do not
    /// confirm.
    pub fn confirmed(&self) -> Result<(), Trouble> {
        let badge = self.badge()?;
        if badge.kind == "session" && !badge.is_fresh(self.app.clock.now()) {
            return Err(Trouble::confirm("password"));
        }
        Ok(())
    }
}
