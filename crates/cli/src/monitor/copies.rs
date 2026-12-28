//! Copies of vault items a monitor keeps for itself, so it can run while the vault is locked.

use anyhow::{Result, bail};
use serde_json::json;

use super::{
    args::VaultArgs,
    scripts,
    session::{self, Session, id_of, name_of},
    show::{self, line},
};
use crate::ask::{self, Answer};

pub async fn vault(session: &Session, args: &VaultArgs) -> Result<u8> {
    if args.allow_scripts {
        return scripts::allow(session, args).await;
    }
    if args.revoke_scripts {
        return scripts::revoke(session, args).await;
    }
    let monitor = session.monitor(&args.one.monitor, false).await?;
    let (id, name) = (id_of(&monitor), name_of(&monitor));
    if args.forget {
        let params = json!({ "id": id });
        session.call("monitor.forgetVault", params).await?;
        return done(
            args,
            id,
            &[],
            &format!("\"{name}\" no longer keeps any vault copy."),
        );
    }
    session::unlock(&session.app).await?;
    let state = session.call("vault.state", json!({})).await?;
    if state["locked"] == true {
        bail!("the vault is locked. Set the vault password in S1POST_VAULT_PASSWORD and run again");
    }
    let count = args.keep.len();
    if !args.yes {
        let question = format!(
            "Items to copy: {count}. The copy opens without the vault password, so anyone who can read the app data \
         folder on this machine can read them. Keep it? [y/N]: "
        );
        match ask::line(&question).await {
            Answer::Typed(typed) if ask::agreed(&typed) => {}
            Answer::Nobody => bail!("cannot ask for confirmation here; add --yes to keep"),
            _ => {
                line("Nothing kept.")?;
                return Ok(0);
            }
        }
    }
    let params = json!({ "id": id, "names": args.keep });
    session.call("monitor.allowVault", params).await?;
    let said = format!("\"{name}\" keeps its own copy of {}.", args.keep.join(", "));
    done(args, id, &args.keep, &said)
}

fn done(args: &VaultArgs, id: &str, kept: &[String], said: &str) -> Result<u8> {
    match args.one.json {
        true => show::json(&json!({ "id": id, "kept": kept }))?,
        false => line(said)?,
    }
    Ok(0)
}
