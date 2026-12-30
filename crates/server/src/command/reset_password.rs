//! Resets a password from the server's machine. Works while the server is running: it only opens
//! the data files and does not take the folder lock.

use std::path::Path;

use super::member::{message, with_store};
use crate::{
    account::{login, member, password, second_factor},
    audit,
    door::error::Trouble,
};

pub async fn reset_password(
    data: &Path,
    name: &str,
    new: Option<String>,
    also_two_factor: bool,
) -> Result<String, Trouble> {
    let phc = match new {
        Some(new) => {
            password::check_policy("password", &new, &crate::account::normal_login(name))?;
            Some(password::hash(new).await?)
        }
        None => None,
    };
    with_store(data, |db, now| {
        let found = member::find(db, name)?;
        if !found.active {
            return Err(Trouble::conflict(&format!(
                "{} is turned off; turn it back on with member on",
                found.login
            )));
        }
        let done = match &phc {
            Some(phc) => {
                login::set_password(db, now, &found.id, phc, None)?;
                format!(
                    "Set a new password for {} and signed out every device. API keys still work.",
                    found.login
                )
            }
            None => {
                let (code, life) = member::code(db, now, &found)?;
                let here = format!(
                    "reset-password {} --password-stdin",
                    super::quoted(&found.login)
                );
                format!(
                    "{}\n\nOr set the password here: {}",
                    message(data, &found.login, &code, life)?,
                    super::typed(data, &here)
                )
            }
        };
        let mut done = done;
        if also_two_factor && second_factor::remove(db, &found.id)? {
            done.push_str("\n\nTwo-factor sign-in is now off for this account.");
            audit::write(
                db,
                now,
                &audit::Entry {
                    act: "twoFactor.off",
                    place: &format!("account:{}", found.id),
                    team: crate::account::team_of(db, &found.id)?.as_deref(),
                    ..audit::Entry::default()
                },
            )?;
        }
        audit::write(
            db,
            now,
            &audit::Entry {
                act: "password.resetByOwner",
                place: &format!("account:{}", found.id),
                team: crate::account::team_of(db, &found.id)?.as_deref(),
                ..audit::Entry::default()
            },
        )?;
        Ok(done)
    })
}
