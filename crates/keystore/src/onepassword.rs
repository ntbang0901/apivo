//! 1Password through the `op` command: the 1Password app running on this machine, or a service
//! account.

use serde_json::Value;

use crate::{
    Entry, Keeper, OnePassword as Config, OnePasswordSignIn, Page, Place, Reach,
    SERVICE_ACCOUNT_TOKEN, Sessions, Status, Store, Trouble, TroubleKind,
    cache::Fetched,
    process::{Output, Run},
};

const SERVICE_ACCOUNT: &str = "OP_SERVICE_ACCOUNT_TOKEN";

pub(crate) fn status(store: &Store, config: &Config) -> Status {
    let needs_token = config.sign_in == OnePasswordSignIn::ServiceAccount;
    if needs_token && store.credentials.get(SERVICE_ACCOUNT_TOKEN).is_none() {
        return Status::NoCredentials;
    }
    Status::Ready { until: None }
}

async fn op(
    keeper: &Keeper,
    store: &Store,
    config: &Config,
    args: &[&str],
    what: &str,
    sessions: &dyn Sessions,
) -> Result<Vec<u8>, Trouble> {
    let mut args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
    let account = config.account.trim();
    let mut env = vec![];
    match config.sign_in {
        OnePasswordSignIn::App => {
            if !account.is_empty() {
                args.push(format!("--account={account}"));
            }
        }
        OnePasswordSignIn::ServiceAccount => {
            let token = store
                .credentials
                .get(SERVICE_ACCOUNT_TOKEN)
                .ok_or_else(|| Trouble::other("enter the service account token"))?;
            env.push((SERVICE_ACCOUNT, token));
        }
    }
    let run = Run {
        program: "op",
        args: &args,
        env: &env,
        // A token left over in the environment would beat the 1Password app without anyone
        // noticing.
        without: &[SERVICE_ACCOUNT],
        what: what.to_owned(),
    };
    let output = keeper.run(store, run, sessions).await.map_err(|trouble| {
        if trouble.kind == TroubleKind::NoTool {
            Trouble::new(
                TroubleKind::NoTool,
                "the \"op\" command was not found. Install the 1Password CLI (macOS: brew install \
                    1password-cli), then select Check again",
            )
        } else {
            trouble
        }
    })?;
    match output.code {
        Some(0) => Ok(output.stdout),
        _ => Err(refused(&output)),
    }
}

/// `op` reports errors as English text for people, so they are recognized by their words.
fn refused(output: &Output) -> Trouble {
    let said = output.stderr.to_lowercase();
    let has = |words: &str| said.contains(words);
    if has("no accounts configured") {
        return Trouble::new(
            TroubleKind::SignIn,
            "1Password has not let the op command use any account. In the 1Password app, turn on \
                \"Integrate with 1Password CLI\". On macOS 27, allow this app to read \"Data \
                shared by 1Password\" in Privacy & Security",
        );
    }
    if has("isn't a vault")
        || has("isn't an item")
        || has("could not find")
        || has("doesn't have a field")
    {
        return Trouble::missing(format!(
            "1Password has nothing at this location: {}",
            output.stderr
        ));
    }
    if has("authorization") || has("not currently signed in") || has("session expired") {
        return Trouble::new(
            TroubleKind::Denied,
            format!("1Password has not allowed the read: {}", output.stderr),
        );
    }
    let why = match output.stderr.as_str() {
        "" => format!("exit code {}", output.code.unwrap_or(-1)),
        text => text.to_owned(),
    };
    Trouble::other(format!("the op command failed: {why}"))
}

pub(crate) async fn read(
    keeper: &Keeper,
    store: &Store,
    config: &Config,
    place: &Place,
    sessions: &dyn Sessions,
) -> Result<Fetched, Trouble> {
    let address = place.path.as_str();
    if !address.starts_with("op://") {
        return Err(Trouble::other(
            "a 1Password location is an op://… address, copied from the 1Password app with Copy \
                Secret Reference",
        ));
    }
    let args = ["read", "--no-newline", address];
    let what = format!("op read {address}");
    let out = op(keeper, store, config, &args, &what, sessions).await?;
    let value = String::from_utf8(out)
        .map_err(|_| Trouble::other("this value is not text, so it cannot go into a request"))?;
    if value.is_empty() {
        return Err(Trouble::missing(
            "the value at this location is empty in the store",
        ));
    }
    let query = address.split_once('?').map_or("", |(_, query)| query);
    let changes = query
        .split('&')
        .any(|part| part == "attribute=otp" || part == "attr=otp");
    Ok(Fetched {
        volatile: changes,
        ..Fetched::plain(Value::String(value))
    })
}

fn listed(out: &[u8]) -> Result<Value, Trouble> {
    serde_json::from_slice(out).map_err(|_| Trouble::other("the op command did not return JSON"))
}

/// An empty `at` lists vaults, `vault:<id>` lists items, `item:<vault>:<id>` lists the fields of
/// one item.
pub(crate) async fn browse(
    keeper: &Keeper,
    store: &Store,
    config: &Config,
    at: &str,
    query: &str,
    sessions: &dyn Sessions,
) -> Result<Page, Trouble> {
    let text = |value: &Value, name: &str| value[name].as_str().map(str::to_owned);
    let mut entries: Vec<Entry> = if at.is_empty() {
        let args = ["vault", "list", "--format", "json"];
        let out = op(keeper, store, config, &args, "op vault list", sessions).await?;
        let vaults = listed(&out)?;
        let vaults = vaults.as_array().into_iter().flatten();
        vaults
            .filter_map(|vault| {
                Some(Entry {
                    name: text(vault, "name")?,
                    place: format!("vault:{}", text(vault, "id")?),
                    folder: true,
                })
            })
            .collect()
    } else if let Some(vault) = at.strip_prefix("vault:") {
        let args = ["item", "list", "--vault", vault, "--format", "json"];
        let out = op(keeper, store, config, &args, "op item list", sessions).await?;
        let items = listed(&out)?;
        let items = items.as_array().into_iter().flatten();
        items
            .filter_map(|item| {
                Some(Entry {
                    name: text(item, "title")?,
                    place: format!("item:{vault}:{}", text(item, "id")?),
                    folder: true,
                })
            })
            .collect()
    } else if let Some((vault, item)) = at.strip_prefix("item:").and_then(|at| at.split_once(':')) {
        let args = ["item", "get", item, "--vault", vault, "--format", "json"];
        let out = op(keeper, store, config, &args, "op item get", sessions).await?;
        let item = listed(&out)?;
        let fields = item["fields"].as_array().into_iter().flatten();
        // The answer includes values: keep only names and addresses and drop the rest right here.
        fields
            .filter_map(|field| {
                Some(Entry {
                    name: text(field, "label")?,
                    place: text(field, "reference")?,
                    folder: false,
                })
            })
            .collect()
    } else {
        return Err(Trouble::other("this location cannot be browsed"));
    };
    let wanted = query.trim().to_lowercase();
    entries.retain(|entry| entry.name.to_lowercase().contains(&wanted));
    Ok(Page {
        entries,
        next: None,
    })
}

pub(crate) async fn check(
    keeper: &Keeper,
    store: &Store,
    config: &Config,
    sessions: &dyn Sessions,
) -> Result<Reach, Trouble> {
    let found = browse(keeper, store, config, "", "", sessions).await?;
    Ok(Reach {
        signed_in: true,
        detail: format!(
            "The op command can read {}",
            s1post_core::plural(found.entries.len(), "vault")
        ),
    })
}
