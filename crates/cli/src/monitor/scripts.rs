//! Lets the scripts of a monitor read the vault, or revokes it, when there is no dialog to click.

use anyhow::{Result, bail};
use serde_json::{Value, json};

use super::{
    args::VaultArgs,
    session::{Session, id_of, name_of},
    show::{self, line},
};
use crate::{
    ask::{self, Answer},
    text::clean,
};

/// Every script the monitor runs that touches the vault, with whether it is already allowed.
pub async fn of(session: &Session, monitor: &str) -> Result<Vec<Value>> {
    let params = json!({ "id": monitor });
    match session.call("monitor.vaultScripts", params).await? {
        Value::Array(all) => Ok(all),
        _ => Ok(vec![]),
    }
}

pub fn is_waiting(script: &Value) -> bool {
    script["allowed"] != true
}

fn listed(script: &Value) -> Result<()> {
    let names = script["names"].as_array().into_iter().flatten();
    let names: Vec<String> = names.map(show::text).collect();
    let reads = match names.is_empty() {
        true => "items whose names are built at run time".into(),
        false => names.join(", "),
    };
    line(&format!(
        "Scripts of \"{}\" use the vault: {reads}",
        show::text(&script["place"])
    ))?;
    let source = script["source"].as_str().unwrap_or_default();
    for one in clean(source).lines() {
        line(&format!("    {one}"))?;
    }
    Ok(())
}

pub async fn allow(session: &Session, args: &VaultArgs) -> Result<u8> {
    if args.one.json && !args.yes {
        bail!(
            "--json does not print the scripts for reading. Run without --json to read them, then add --yes to allow"
        );
    }
    let monitor = session.monitor(&args.one.monitor, false).await?;
    let (id, name) = (id_of(&monitor), name_of(&monitor));
    let mut waiting = of(session, id).await?;
    waiting.retain(is_waiting);
    if waiting.is_empty() {
        return done(args, id, &waiting, "No script is waiting for permission.");
    }
    if !args.one.json {
        for script in &waiting {
            listed(script)?;
        }
    }
    if !args.yes {
        let question = "Once allowed, these scripts read the vault without asking, including on manual sends in the \
                        app. A changed script has to be allowed again. Allow? [y/N]: ";
        match ask::line(question).await {
            Answer::Typed(typed) if ask::agreed(&typed) => {}
            Answer::Nobody => {
                bail!(
                    "cannot ask for confirmation here; read the scripts and then add --yes to \
                     allow"
                )
            }
            _ => {
                line("Nothing allowed.")?;
                return Ok(0);
            }
        }
    }
    let sources: Vec<&Value> = waiting.iter().map(|script| &script["source"]).collect();
    let params = json!({ "id": id, "sources": sources });
    session.call("monitor.allowScripts", params).await?;
    let said = format!("Allowed. \"{name}\" can run those scripts.");
    done(args, id, &waiting, &said)
}

/// Permission is granted per collection, so revoking covers the whole collection.
pub async fn revoke(session: &Session, args: &VaultArgs) -> Result<u8> {
    let monitor = session.monitor(&args.one.monitor, false).await?;
    let id = id_of(&monitor);
    let mut allowed = of(session, id).await?;
    allowed.retain(|script| !is_waiting(script));
    let mut owners: Vec<(&str, String)> = vec![];
    for script in &allowed {
        let owner = script["owner"].as_str().unwrap_or_default();
        if !owners.iter().any(|(known, _)| *known == owner) {
            owners.push((owner, show::text(&script["owner_name"])));
        }
    }
    if owners.is_empty() {
        return done(args, id, &allowed, "No script has been allowed yet.");
    }
    for (owner, _) in &owners {
        let params = json!({ "workspace": session.workspace, "owner": owner });
        session.call("vault.revoke", params).await?;
    }
    let names: Vec<&str> = owners.iter().map(|(_, name)| name.as_str()).collect();
    let said = format!(
        "Scripts in {} can no longer read the vault without asking, including on manual sends in the app.",
        names.join(", ")
    );
    done(args, id, &allowed, &said)
}

fn done(args: &VaultArgs, id: &str, scripts: &[Value], said: &str) -> Result<u8> {
    match args.one.json {
        true => show::json(&json!({ "id": id, "scripts": scripts }))?,
        false => line(said)?,
    }
    Ok(0)
}
