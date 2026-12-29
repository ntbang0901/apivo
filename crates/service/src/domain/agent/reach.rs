//! Where secrets may go and which scripts the user ran. Both are recorded only from what the user
//! did or agreed to, so editing a workspace file cannot widen them.

use std::collections::HashSet;

use apivo_core::{Part, Request, Scopes};
use apivo_local::{HistoryFilter, script_hash};
use apivo_model::{Collection, Encoding, Node, RequestDef, UrlDef, substitute};
use apivo_runner::Redactor;
use serde_json::Value;

use crate::{ApiError, ctx::Ctx};

/// The pair recorded once history has been read into the table.
const SEEDED: &str = "seeded";
/// Shorter values match too much ordinary text to follow.
const SHORTEST: usize = 4;

pub(super) fn origin_of(url: &str) -> Option<String> {
    let wire = UrlDef::parse(url).to_wire(Encoding::Standard).ok()?;
    Some(wire.origin())
}

/// Addresses the user has sent to. The first time, history fills them in, without any secret.
pub(super) fn known_origins(ctx: &Ctx) -> Result<HashSet<String>, ApiError> {
    let workspace = ctx.space()?.id.clone();
    let db = ctx.db();
    let mut found = db.agent_reaches(&workspace)?;
    if !found.iter().any(|one| one.secret == SEEDED) {
        let filter = HistoryFilter {
            limit: Some(5000),
            ..HistoryFilter::default()
        };
        for entry in db.history(&workspace, &filter)? {
            // An address that was never reached says nothing.
            if let Some(origin) = origin_of(&entry.url).filter(|_| entry.status.is_some()) {
                db.add_agent_reach(&workspace, "", &origin)?;
            }
        }
        db.add_agent_reach(&workspace, SEEDED, "")?;
        found = db.agent_reaches(&workspace)?;
    }
    Ok(found
        .into_iter()
        .filter(|one| one.secret.is_empty())
        .map(|one| one.origin)
        .collect())
}

pub(super) fn known_pairs(ctx: &Ctx) -> Result<HashSet<(String, String)>, ApiError> {
    let found = ctx.db().agent_reaches(&ctx.space()?.id)?;
    Ok(found
        .into_iter()
        .filter(|one| !one.secret.is_empty() && one.secret != SEEDED)
        .map(|one| (one.secret, one.origin))
        .collect())
}

pub(super) fn record_pair(ctx: &Ctx, secret: &str, origin: &str) -> Result<(), ApiError> {
    let workspace = &ctx.space()?.id;
    ctx.db().add_agent_reach(workspace, secret, origin)?;
    Ok(())
}

/// Every secret a send could carry, by the name shown to the user.
#[derive(Default)]
pub(super) struct Secrets(Vec<(String, Redactor)>);

fn finder(value: &str) -> Redactor {
    let mut redactor = Redactor::new();
    redactor.hide_encoded(value);
    redactor
}

impl Secrets {
    pub fn new(ctx: &Ctx, scopes: &Scopes, collection: &Collection) -> Result<Self, ApiError> {
        let mut found = vec![];
        let all = [
            &scopes.local,
            &scopes.data,
            &scopes.environment,
            &scopes.collection,
            &scopes.globals,
        ];
        for variable in all.iter().flat_map(|scope| &scope.values) {
            let text = variable.value.as_str().unwrap_or_default();
            let secret = variable.kind.as_deref() == Some("secret");
            if secret && text.len() >= SHORTEST && !text.contains("{{") {
                found.push((format!("{{{{{}}}}}", variable.key), finder(text)));
            }
        }
        let mut typed = Redactor::new();
        typed.learn_collection(collection);
        found.push(("{{typed authorization}}".to_owned(), typed));
        // A locked vault gives no value to the send either.
        if let Some(key) = ctx.db().vault_key().ok().flatten() {
            for item in ctx.db().vault_items()? {
                if let Ok(Some(value)) = ctx.db().vault_value(&key, &item.id)
                    && value.len() >= SHORTEST
                {
                    found.push((format!("{{{{vault:{}}}}}", item.name), finder(&value)));
                }
            }
        }
        Ok(Self(found))
    }

    pub fn names(&self) -> impl Iterator<Item = &String> {
        self.0.iter().map(|(name, _)| name)
    }

    /// The names of the secrets somewhere in this request.
    pub fn carried(&self, request: &Request) -> Vec<String> {
        let mut url = request.url.clone();
        url.fragment = None;
        let url = url.to_string();
        let has = |redactor: &Redactor, text: &str| *redactor.known(text) != *text;
        let found = |redactor: &Redactor| {
            has(redactor, &url)
                || request
                    .headers
                    .iter()
                    .any(|header| has(redactor, &header.value) || has(redactor, &header.name))
                || request.body.parts().iter().any(|part| match part {
                    Part::Bytes(bytes) => redactor.is_in(bytes),
                    Part::File { .. } => false,
                })
        };
        let mut names: Vec<String> = self
            .0
            .iter()
            .filter(|(_, redactor)| found(redactor))
            .map(|(name, _)| name.clone())
            .collect();
        names.sort();
        names.dedup();
        names
    }
}

/// An address with its variables filled in, as sending does.
fn resolve(text: &str, scopes: &Scopes) -> String {
    let order = [&scopes.environment, &scopes.collection, &scopes.globals];
    let lookup = |name: &str| {
        let value = order.iter().find_map(|scope| scope.get(name))?;
        Some(match value {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        })
    };
    substitute(text, &lookup, &mut vec![])
}

pub(super) fn typed_origin(request: &RequestDef, scopes: &Scopes) -> Option<String> {
    origin_of(&resolve(&request.url.text(), scopes))
}

/// A chosen request, with what it inherits.
pub(super) struct Chosen<'a> {
    pub request: &'a RequestDef,
    /// The request and the authorization above it, as text to look for variable names in.
    text: String,
    /// The scripts that run for it: the collection's, its folders' and its own.
    scripts: Vec<&'a str>,
}

pub(super) fn chosen<'a>(
    collection: &'a Collection,
    wanted: &dyn Fn(&str) -> bool,
) -> Vec<Chosen<'a>> {
    fn sources(events: &[apivo_model::Event]) -> impl Iterator<Item = &str> {
        events
            .iter()
            .map(|event| event.source.as_str())
            .filter(|source| !source.trim().is_empty())
    }
    fn walk<'a>(
        nodes: &'a [Node],
        above: &str,
        scripts: &[&'a str],
        wanted: &dyn Fn(&str) -> bool,
        into: &mut Vec<Chosen<'a>>,
    ) {
        for node in nodes {
            match node {
                Node::Folder(folder) => {
                    let above = format!("{above}{:?}", folder.auth);
                    let mut scripts = scripts.to_vec();
                    scripts.extend(sources(&folder.events));
                    walk(&folder.nodes, &above, &scripts, wanted, into);
                }
                Node::Item(item) => {
                    if item.id.as_deref().is_some_and(wanted) {
                        let mut scripts = scripts.to_vec();
                        scripts.extend(sources(&item.events));
                        into.push(Chosen {
                            request: &item.request,
                            text: format!("{above}{:?}", item.request),
                            scripts,
                        });
                    }
                }
            }
        }
    }
    let mut found = vec![];
    let above = format!("{:?}", collection.auth);
    let scripts: Vec<&str> = sources(&collection.events).collect();
    walk(&collection.nodes, &above, &scripts, wanted, &mut found);
    found
}

/// The user sent or ran these requests: remember where their secrets went and that their scripts
/// were theirs to run.
pub(crate) fn record_user_send(
    ctx: &Ctx,
    collection: &Collection,
    scopes: &Scopes,
    wanted: &dyn Fn(&str) -> bool,
) {
    noted(ctx, sent_by_user(ctx, collection, scopes, wanted));
}

fn sent_by_user(
    ctx: &Ctx,
    collection: &Collection,
    scopes: &Scopes,
    wanted: &dyn Fn(&str) -> bool,
) -> Result<(), ApiError> {
    if ctx.agent.is_some() || ctx.monitor.is_some() {
        return Ok(());
    }
    let workspace = ctx.space()?.id.clone();
    let order = [&scopes.environment, &scopes.collection, &scopes.globals];
    let secrets: Vec<String> = order
        .iter()
        .flat_map(|scope| &scope.values)
        .filter(|variable| variable.kind.as_deref() == Some("secret"))
        .map(|variable| format!("{{{{{}}}}}", variable.key))
        .collect();
    let vaulted: Vec<String> = ctx
        .db()
        .vault_items()?
        .into_iter()
        .map(|item| format!("{{{{vault:{}}}}}", item.name))
        .collect();
    // A run may hold hundreds of requests: gather first, then write only what is new.
    let mut pairs = HashSet::new();
    let mut scripts = HashSet::new();
    for one in chosen(collection, wanted) {
        scripts.extend(one.scripts.iter().copied());
        let Some(origin) = typed_origin(one.request, scopes) else {
            continue;
        };
        pairs.insert((String::new(), origin.clone()));
        pairs.insert(("{{typed authorization}}".to_owned(), origin.clone()));
        for name in secrets.iter().chain(&vaulted) {
            if one.text.contains(name) {
                pairs.insert((name.clone(), origin.clone()));
            }
        }
        // A token server the user signs in through is an address they use.
        for word in one.text.split('"') {
            let address = resolve(word, scopes);
            let is_address = address.starts_with("http://") || address.starts_with("https://");
            if let Some(origin) = origin_of(&address).filter(|_| is_address) {
                pairs.insert((String::new(), origin));
            }
        }
    }
    let known: HashSet<(String, String)> = ctx
        .db()
        .agent_reaches(&workspace)?
        .into_iter()
        .map(|one| (one.secret, one.origin))
        .collect();
    for (secret, origin) in pairs.difference(&known) {
        record_pair(ctx, secret, origin)?;
    }
    let listed: HashSet<Vec<u8>> = ctx
        .db()
        .agent_scripts(&workspace)?
        .into_iter()
        .map(|one| one.hash)
        .collect();
    for source in scripts {
        if !listed.contains(&script_hash(source)) {
            ctx.db()
                .record_agent_script(&workspace, source, true, "", "", false)?;
        }
    }
    Ok(())
}

/// Every address the user's own send reached, script requests and redirects included. No secret
/// is tied to these: only what the user addressed receives one.
pub(crate) fn record_reached<'a>(ctx: &Ctx, urls: impl Iterator<Item = &'a str>) {
    noted(ctx, reached(ctx, urls));
}

/// Not being able to remember only means an agent asks again, so the user's send goes on.
fn noted(ctx: &Ctx, done: Result<(), ApiError>) {
    if let Err(error) = done {
        let why = crate::diary::scrub(&error.message);
        ctx.app
            .diary()
            .note(&format!("could not record what was sent: {why}"));
    }
}

fn reached<'a>(ctx: &Ctx, urls: impl Iterator<Item = &'a str>) -> Result<(), ApiError> {
    if ctx.agent.is_some() || ctx.monitor.is_some() {
        return Ok(());
    }
    for origin in urls.filter_map(origin_of) {
        record_pair(ctx, "", &origin)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use apivo_core::{Scope, Variable};

    use super::*;

    fn scope(values: Vec<Variable>) -> Scope {
        Scope {
            values,
            ..Scope::default()
        }
    }

    #[test]
    fn an_address_is_filled_in_as_sending_does() {
        let mut off = Variable::new("host", "off.example");
        off.disabled = true;
        let mut values = vec![Variable::new("port", 8080), off];
        // Each name stands for the next one ten times over.
        for n in 0..12 {
            let next = format!("{{{{x{}}}}}", n + 1).repeat(10);
            values.push(Variable::new(format!("x{n}"), next));
        }
        let scopes = Scopes {
            environment: scope(values),
            collection: scope(vec![Variable::new("host", "{{name}}.example")]),
            globals: scope(vec![Variable::new("name", "shop")]),
            ..Scopes::default()
        };
        let address = resolve("http://{{host}}:{{port}}/", &scopes);
        assert_eq!(address, "http://shop.example:8080/");
        assert!(resolve("{{x0}}", &scopes).len() < 200 << 20);
    }
}
