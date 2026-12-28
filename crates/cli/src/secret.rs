//! The `s1post secret` command: this machine's vault, shared with the app. No command prints a value.

use s1post_core::plural;
use std::{
    io::{self, IsTerminal, Write},
    sync::Arc,
};

use anyhow::{Context, Result, anyhow, bail};
use s1post_keystore::Place;
use s1post_local::{
    DbError, NewVaultItem, VaultChange, VaultItem, VaultLink, check_vault_name, vault_name,
};
use s1post_runner::{HostRule, VAULT_PREFIX};
use serde_json::{Value, json};

use crate::{
    args::{CheckSecretsArgs, CreateSecretArgs, LinkSecretArgs, ListSecretsArgs, SecretCommand},
    ask::{Answer, hidden},
    interrupt::Interrupt,
    keystore::{self, Desk},
    output::print,
    text::{self, clean},
    vault,
};

/// Returns the exit code.
pub async fn run(command: SecretCommand) -> Result<u8> {
    match command {
        SecretCommand::Create(args) => create(args).await,
        SecretCommand::List(args) => list(&args),
        SecretCommand::Link(args) => link(args).await,
        SecretCommand::Check(args) => check(args).await,
    }
}

/// Only the ID goes to stdout, so other scripts can use it.
async fn create(args: CreateSecretArgs) -> Result<u8> {
    let name = vault_name(&args.name);
    check_vault_name(&name).map_err(|reason| anyhow!(reason))?;
    let rules = HostRule::list(&args.domain).map_err(|reason| anyhow!(reason))?;
    let db = Arc::new(vault::open_or_create()?);
    if db.vault_item(&name)?.is_some() {
        return Err(DbError::NameTaken(name).into());
    }
    let Some(value) = value(&name).await? else {
        return Ok(Interrupt::Key.code());
    };
    let key = vault::unlock(&db).await?;
    let new = NewVaultItem {
        name: name.clone(),
        value: Some(value),
        note: args.note.unwrap_or_default(),
        domains: rules.iter().map(HostRule::to_string).collect(),
        enabled: true,
        link: None,
    };
    let id = db.add_vault_item(&key, &new)?;
    let _ = writeln!(
        io::stderr(),
        "Saved \"{name}\" in the vault. Use it in requests as {{{{{VAULT_PREFIX}{name}}}}}"
    );
    print(format!("{id}\n").as_bytes())?;
    Ok(0)
}

/// `None` when the user gives up.
async fn value(name: &str) -> Result<Option<String>> {
    if io::stdin().is_terminal() {
        return match hidden(&format!("Value of \"{name}\": ")).await {
            Answer::Typed(value) if value.is_empty() => bail!("no value entered"),
            Answer::Typed(value) => Ok(Some(value)),
            Answer::Cancelled => Ok(None),
            Answer::Nobody => bail!("there is no way to ask here, pass the value on stdin"),
        };
    }
    let text = io::read_to_string(io::stdin()).context("cannot read the value from stdin")?;
    // `echo` and most programs add a newline that is not part of the value.
    let value = text.strip_suffix('\n').unwrap_or(&text);
    let value = value.strip_suffix('\r').unwrap_or(value);
    if value.is_empty() {
        bail!("stdin is empty. Pass the value on stdin, or run in a terminal to be asked");
    }
    Ok(Some(value.to_owned()))
}

/// The link lives on this machine, so CI can create the item without any value.
async fn link(args: LinkSecretArgs) -> Result<u8> {
    let name = vault_name(&args.name);
    check_vault_name(&name).map_err(|reason| anyhow!(reason))?;
    let rules = HostRule::list(&args.domain).map_err(|reason| anyhow!(reason))?;
    let db = Arc::new(vault::open_or_create()?);
    let stores = db.vault_stores()?;
    let Some(row) = stores.iter().find(|row| row.name == args.from.trim()) else {
        let known: Vec<&str> = stores.iter().map(|row| row.name.as_str()).collect();
        match known.is_empty() {
            true => {
                bail!("no external store is connected. Open the app, go to Vault, External stores")
            }
            false => bail!(
                "no connection \"{}\". Available: {}",
                args.from,
                known.join(", ")
            ),
        }
    };
    let old = db.vault_item(&name)?;
    if old
        .as_ref()
        .is_some_and(|item| item.has_value && item.link.is_none())
    {
        bail!("item \"{name}\" holds its own value. Delete it in the app or choose another name");
    }
    let key = vault::unlock(&db).await?;
    let store = keystore::store(&db, &key, row).map_err(|reason| anyhow!(reason))?;
    let mut place = Place::read(store.config.kind(), &args.at).map_err(|reason| anyhow!(reason))?;
    let keeper = keystore::keeper(keystore::usual_network()).map_err(|reason| anyhow!(reason))?;
    let desk = Desk {
        db: db.clone(),
        key: key.clone(),
    };
    // Write it in a form the run need not ask about again. If it cannot be asked yet, keep the typed text.
    if let Ok(full) = keeper.resolve(&store, &place, &desk).await {
        place = full;
    }
    let link = VaultLink {
        store: row.id.clone(),
        place: place.to_string(),
    };
    let domains: Vec<String> = rules.iter().map(HostRule::to_string).collect();
    match old {
        Some(item) => {
            if !domains.is_empty() {
                let change = VaultChange {
                    domains: Some(domains),
                    ..VaultChange::default()
                };
                db.change_vault_item(&item.id, &change)?;
            }
            db.set_vault_link(&item.id, &link)?;
        }
        None => {
            let new = NewVaultItem {
                name: name.clone(),
                domains,
                enabled: true,
                link: Some(link),
                ..NewVaultItem::default()
            };
            db.add_vault_item(&key, &new)?;
        }
    }
    let _ = writeln!(
        io::stderr(),
        "\"{name}\" is read from \"{}\" at {place}. Use it in requests as {{{{{VAULT_PREFIX}{name}}}}}",
        row.name
    );
    Ok(0)
}

/// Exits with code 1 when an item cannot be fetched.
async fn check(args: CheckSecretsArgs) -> Result<u8> {
    let Some(db) = vault::open()?.map(Arc::new) else {
        bail!("the vault is empty");
    };
    let mut items = db.vault_items()?;
    match &args.name {
        Some(name) => {
            let name = vault_name(name);
            items.retain(|item| item.name == name);
            match items.first() {
                None => bail!("there is no item \"{name}\" in the vault"),
                Some(item) if item.link.is_none() => {
                    bail!("item \"{name}\" does not come from an external store")
                }
                Some(_) => {}
            }
        }
        None => items.retain(|item| item.link.is_some()),
    }
    if items.is_empty() {
        let _ = writeln!(io::stderr(), "No item comes from an external store");
        return Ok(0);
    }
    let key = vault::unlock(&db).await?;
    let keeper = keystore::keeper(keystore::usual_network()).map_err(|reason| anyhow!(reason))?;
    let desk = Desk {
        db: db.clone(),
        key,
    };
    let mut broken = false;
    for item in &items {
        let Some(link) = &item.link else {
            continue;
        };
        let line = match keystore::fetch(&keeper, &desk, item, link).await {
            Ok(value) => format!(
                "{}: fetched, {}",
                clean(&item.name),
                plural(value.chars().count(), "character")
            ),
            Err(reason) => {
                broken = true;
                format!("{}: {}", clean(&item.name), clean(&reason))
            }
        };
        print(format!("{line}\n").as_bytes())?;
    }
    Ok(u8::from(broken))
}

/// Names are not secret, so they are listed even while the vault is locked, as in the app.
fn list(args: &ListSecretsArgs) -> Result<u8> {
    let db = vault::open()?;
    let items = db.as_ref().map_or(Ok(vec![]), |db| db.vault_items())?;
    let stores = db.as_ref().map_or(Ok(vec![]), |db| db.vault_stores())?;
    let from = |item: &VaultItem| {
        item.link.as_ref().map(|link| {
            let store = stores.iter().find(|store| store.id == link.store);
            let name = store.map_or("removed store", |store| store.name.as_str());
            (name.to_owned(), link.place.clone())
        })
    };
    if args.json {
        let all: Vec<Value> = items.iter().map(|item| view(item, from(item))).collect();
        print(format!("{:#}\n", Value::from(all)).as_bytes())?;
    } else if items.is_empty() {
        let _ = writeln!(
            io::stderr(),
            "The vault is empty. Add an item with: s1post secret create <NAME>"
        );
    } else {
        let rows: Vec<_> = items.iter().map(|item| (item, from(item))).collect();
        print(listing(&rows).as_bytes())?;
    }
    Ok(0)
}

fn view(item: &VaultItem, from: Option<(String, String)>) -> Value {
    json!({
        "from": from.map(|(store, place)| json!({ "store": store, "place": place })),
        "id": item.id,
        "name": item.name,
        "note": item.note,
        "domains": item.domains,
        "enabled": item.enabled,
        "hasValue": item.has_value,
        "usedAt": item.used_at,
        "updatedAt": item.updated_at,
    })
}

fn listing(items: &[(&VaultItem, Option<(String, String)>)]) -> String {
    let mut rows = vec![
        ["NAME", "SEND TO", "STATUS", "SOURCE", "ID"]
            .map(str::to_owned)
            .to_vec(),
    ];
    rows.extend(items.iter().map(|(item, from)| {
        let hosts = if item.domains.is_empty() {
            "any host".to_owned()
        } else {
            item.domains.join(", ")
        };
        let state = match (item.enabled, item.has_value) {
            (true, true) => "ready",
            (true, false) => "no value",
            (false, _) => "disabled",
        };
        vec![
            clean(&item.name).into_owned(),
            hosts,
            state.to_owned(),
            from.as_ref().map_or_else(
                || "vault".to_owned(),
                |(store, place)| clean(&format!("{store}: {place}")).into_owned(),
            ),
            item.id.clone(),
        ]
    }));
    text::table(&rows)
}
