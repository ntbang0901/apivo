//! Where secrets may go, and which scripts run sealed. Both are recorded only from what the user did
//! or agreed to, so editing a workspace file cannot widen them.

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use apivo_agent::policy::{Ceiling, is_safe};
use apivo_core::{Part, Request, Scope, Scopes, WireUrl};
use apivo_local::{HistoryFilter, script_hash};
use apivo_model::{Collection, Encoding, Node, RequestDef, UrlDef};
use apivo_runner::{Barred, Guard, Redactor, Seal, Source};
use apivo_store::{Doc, StoreError, Tree, Workspace, collection_to_model, new_id};

use super::Seat;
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

/// Keeps each secret on the addresses it was sent to before; for an agent, keeps every request on
/// known addresses within the workspace's limits.
struct Doorkeeper {
    secrets: Arc<Secrets>,
    pairs: HashSet<(String, String)>,
    origins: HashSet<String>,
    /// Set for an agent.
    strict: Option<Ceiling>,
}

impl Guard for Doorkeeper {
    fn check(&self, request: &mut Request, redirected: bool) -> Result<Option<String>, Barred> {
        let origin = request.url.origin();
        let barred = |secret: &str| Barred {
            secret: secret.to_owned(),
            host: request.url.host_header(),
            redirected,
        };
        if let Some(ceiling) = &self.strict {
            let inside =
                ceiling.lets_host(&request.url.host) && ceiling.lets_method(&request.method);
            if !inside || !self.origins.contains(&origin) {
                return Err(barred(""));
            }
        }
        let strange = |request: &Request| {
            let carried = self.secrets.carried(request);
            carried
                .into_iter()
                .find(|name| !self.pairs.contains(&(name.clone(), origin.clone())))
        };
        let Some(name) = strange(request) else {
            return Ok(None);
        };
        if redirected {
            // A redirect may only need to lose the header holding it.
            let names: Vec<String> = request
                .headers
                .iter()
                .filter(|header| {
                    ["authorization", "cookie", "proxy-authorization"]
                        .contains(&header.name.to_ascii_lowercase().as_str())
                })
                .map(|header| header.name.clone())
                .collect();
            for header in &names {
                request.headers.remove(header);
            }
            if strange(request).is_none() {
                return Ok(Some(format!(
                    "you have never sent \"{name}\" to {}, so {} was not sent along",
                    request.url.host_header(),
                    names.join(", ")
                )));
            }
        }
        Err(barred(&name))
    }
}

#[derive(Debug)]
struct Sealing {
    /// For an agent, the reviewed scripts; for the user, those still to review.
    listed: HashSet<Vec<u8>>,
    for_agent: bool,
    origins: HashSet<String>,
    ceiling: Ceiling,
    guard: Doorkeeping,
    /// Who sends, when it is an agent.
    seat: Asking,
}

struct Doorkeeping(Arc<Doorkeeper>);

impl std::fmt::Debug for Doorkeeping {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Doorkeeper")
    }
}

#[derive(Clone)]
struct Asking(Option<Arc<Seat>>);

impl std::fmt::Debug for Asking {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Asking")
    }
}

/// Keeps an agent's own request to what the user was asked about, whatever a script made of it or
/// whoever edited it since.
struct AsAsked {
    keeper: Arc<Doorkeeper>,
    seat: Arc<Seat>,
}

impl Guard for AsAsked {
    fn check(&self, request: &mut Request, redirected: bool) -> Result<Option<String>, Barred> {
        if !self.seat.approves(&request.method, &request.url.origin()) {
            return Err(Barred {
                secret: String::new(),
                host: format!("{} {}", request.method, request.url.host_header()),
                redirected,
            });
        }
        self.keeper.check(request, redirected)
    }
}

impl Seal for Sealing {
    fn covers(&self, source: &str) -> bool {
        self.listed.contains(&script_hash(source)) != self.for_agent
    }

    fn lets(&self, method: &str, url: &WireUrl) -> bool {
        let origin = url.origin();
        let agreed = self
            .seat
            .0
            .as_ref()
            .is_some_and(|seat| seat.approves(method, &origin));
        self.origins.contains(&origin)
            && self.ceiling.lets_host(&url.host)
            && (agreed || is_safe(method))
    }

    fn guard(&self, source: Source) -> Option<Arc<dyn Guard>> {
        let keeper = self.guard.0.clone();
        Some(match (&self.seat.0, source) {
            (Some(seat), Source::Request) => Arc::new(AsAsked {
                keeper,
                seat: seat.clone(),
            }),
            _ => keeper,
        })
    }
}

/// The text of every script the engine would run for this collection.
pub(super) fn sources_in(collection: &Collection) -> Vec<String> {
    fn walk<'a>(nodes: &'a [Node], into: &mut Vec<&'a apivo_model::Event>) {
        for node in nodes {
            match node {
                Node::Folder(folder) => {
                    into.extend(&folder.events);
                    walk(&folder.nodes, into);
                }
                Node::Item(item) => into.extend(&item.events),
            }
        }
    }
    let mut events: Vec<_> = collection.events.iter().collect();
    walk(&collection.nodes, &mut events);
    events
        .into_iter()
        .filter(|event| !event.source.trim().is_empty())
        .map(|event| event.source.clone())
        .collect()
}

fn sources_of(doc: &Doc) -> Vec<String> {
    let tree = Tree {
        id: new_id(),
        doc: Arc::new(doc.clone()),
        children: vec![],
    };
    sources_in(&collection_to_model(&tree))
}

/// Scripts an agent wrote run sealed until the user reviews them.
pub(super) fn note_agent_scripts(
    ctx: &Ctx,
    id: &str,
    old: Option<&Doc>,
    new: &Doc,
) -> Result<(), ApiError> {
    let before: HashSet<String> = old.map(sources_of).into_iter().flatten().collect();
    let workspace = &ctx.space()?.id;
    for source in sources_of(new) {
        if !before.contains(&source) {
            // Text the user already ran stays reviewed.
            ctx.db()
                .record_agent_script(workspace, &source, false, id, new.name(), false)?;
        }
    }
    Ok(())
}

/// The user editing an unreviewed script has not reviewed it by doing so.
pub(crate) fn note_saved_scripts(
    ctx: &Ctx,
    id: &str,
    old: Option<&Doc>,
    new: &Doc,
) -> Result<(), ApiError> {
    let waiting = unreviewed(ctx)?;
    let waits = |source: &String| waiting.contains(&script_hash(source));
    if old.is_some_and(|old| sources_of(old).iter().any(waits)) {
        note_agent_scripts(ctx, id, old, new)?;
    }
    Ok(())
}

fn unreviewed(ctx: &Ctx) -> Result<HashSet<Vec<u8>>, ApiError> {
    let all = ctx.db().agent_scripts(&ctx.space()?.id)?;
    Ok(all
        .into_iter()
        .filter(|one| !one.reviewed)
        .map(|one| one.hash)
        .collect())
}

fn names_in(text: &str, into: &mut Vec<String>) {
    for part in text.split("{{").skip(1) {
        if let Some((name, _)) = part.split_once("}}") {
            into.push(name.trim().to_owned());
        }
    }
}

/// Variables that decide where some request goes or how it signs in, directly or through another
/// variable. Changing one is changing an address.
pub(super) fn address_variables(files: &Workspace) -> Result<HashSet<String>, StoreError> {
    variables_in(files, &["/url", "/auth", "/settings/proxy"])
}

/// Variables written in one of these places of some item, directly or through another variable.
pub(super) fn variables_in(
    files: &Workspace,
    places: &[&str],
) -> Result<HashSet<String>, StoreError> {
    let mut wanted = vec![];
    let mut values: Vec<(String, String)> = vec![];
    for entry in files.entries() {
        let doc = serde_json::to_value(entry.doc.as_ref())
            .map_err(|error| StoreError::Refused(error.to_string()))?;
        for place in places {
            if let Some(part) = doc.pointer(place) {
                names_in(&part.to_string(), &mut wanted);
            }
        }
        for variable in doc["variables"].as_array().into_iter().flatten() {
            if let Some(name) = variable["name"].as_str() {
                values.push((name.to_owned(), variable["value"].to_string()));
            }
        }
    }
    let mut found = HashSet::new();
    while let Some(name) = wanted.pop() {
        if found.insert(name.clone()) {
            for (_, value) in values.iter().filter(|(other, _)| *other == name) {
                names_in(value, &mut wanted);
            }
        }
    }
    Ok(found)
}

/// Replaces `{{name}}` in an address the way the variables would.
fn resolve(text: &str, scopes: &[&Scope]) -> String {
    let mut values = HashMap::new();
    for scope in scopes.iter().rev() {
        for variable in scope.values.iter().filter(|one| !one.disabled) {
            if let Some(value) = variable.value.as_str() {
                values.insert(variable.key.as_str(), value);
            }
        }
    }
    let mut text = text.to_owned();
    for _ in 0..5 {
        for (name, value) in &values {
            text = text.replace(&format!("{{{{{name}}}}}"), value);
        }
    }
    text
}

fn typed_origin(request: &RequestDef, scopes: &Scopes) -> Option<String> {
    let order = [&scopes.environment, &scopes.collection, &scopes.globals];
    origin_of(&resolve(&request.url.text(), &order))
}

/// A chosen request, with what it inherits.
struct Chosen<'a> {
    request: &'a RequestDef,
    /// The request and the authorization above it, as text to look for variable names in.
    text: String,
    /// The scripts that run for it: the collection's, its folders' and its own.
    scripts: Vec<&'a str>,
}

fn chosen<'a>(collection: &'a Collection, wanted: &dyn Fn(&str) -> bool) -> Vec<Chosen<'a>> {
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
            let address = resolve(word, &order);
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

/// How this send or run treats secrets and scripts. `None` runs everything as usual.
pub(crate) fn seal_for(
    ctx: &Ctx,
    collection: &Collection,
    scopes: &Scopes,
    target: Option<&str>,
) -> Option<Arc<dyn Seal>> {
    let built = sealing(ctx, collection, scopes, target);
    match built {
        Ok(seal) => seal.map(|seal| Arc::new(seal) as Arc<dyn Seal>),
        // Not knowing what may be shown, show and send nothing.
        Err(_) => Some(Arc::new(Sealing {
            listed: HashSet::new(),
            for_agent: true,
            origins: HashSet::new(),
            ceiling: Ceiling::default(),
            guard: Doorkeeping(Arc::new(Doorkeeper {
                secrets: Arc::default(),
                pairs: HashSet::new(),
                origins: HashSet::new(),
                strict: Some(Ceiling::default()),
            })),
            seat: Asking(ctx.agent.clone()),
        })),
    }
}

/// A run reads its variables collection by collection, so the scopes come along.
pub(crate) fn seal_for_run(
    ctx: &Ctx,
    collection: &Collection,
    scopes: &Scopes,
) -> Option<Arc<dyn Seal>> {
    seal_for(ctx, collection, scopes, None)
}

fn sealing(
    ctx: &Ctx,
    collection: &Collection,
    scopes: &Scopes,
    target: Option<&str>,
) -> Result<Option<Sealing>, ApiError> {
    let for_agent = ctx.agent.is_some();
    let listed: HashSet<Vec<u8>> = if for_agent {
        let all = ctx.db().agent_scripts(&ctx.space()?.id)?;
        let reviewed = all.into_iter().filter(|one| one.reviewed);
        reviewed.map(|one| one.hash).collect()
    } else {
        let waiting = unreviewed(ctx)?;
        let used = sources_in(collection);
        if !used.iter().any(|one| waiting.contains(&script_hash(one))) {
            return Ok(None);
        }
        waiting
    };
    let secrets = Arc::new(Secrets::new(ctx, scopes, collection)?);
    let mut origins = known_origins(ctx)?;
    let mut pairs = known_pairs(ctx)?;
    // The user pressed Send on the address as typed, so that one is theirs.
    if !for_agent {
        let wanted = |id: &str| target.is_none_or(|one| one == id);
        for one in chosen(collection, &wanted) {
            if let Some(origin) = typed_origin(one.request, scopes) {
                pairs.extend(
                    secrets
                        .0
                        .iter()
                        .map(|(name, _)| (name.clone(), origin.clone())),
                );
                origins.insert(origin);
            }
        }
    }
    let ceiling = ctx
        .agent
        .as_ref()
        .map(|seat| seat.ceiling.clone())
        .unwrap_or_default();
    let guard = Doorkeeper {
        secrets,
        pairs,
        origins: origins.clone(),
        strict: for_agent.then(|| ceiling.clone()),
    };
    Ok(Some(Sealing {
        listed,
        for_agent,
        origins,
        ceiling,
        guard: Doorkeeping(Arc::new(guard)),
        seat: Asking(ctx.agent.clone()),
    }))
}
