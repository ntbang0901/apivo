//! What keeps a send within bounds: secrets on known addresses, unreviewed scripts sealed, and an
//! agent on what the user was asked about.

use std::{collections::HashSet, sync::Arc};

use apivo_agent::policy::{Ceiling, is_safe};
use apivo_core::{Request, Scopes, WireUrl};
use apivo_local::script_hash;
use apivo_model::Collection;
use apivo_runner::{Barred, Guard, Seal, Source};

use super::{
    Allowance, Seat,
    reach::{Secrets, chosen, known_origins, known_pairs, typed_origin},
    scripts::{sources_in, unreviewed},
};
use crate::{ApiError, ctx::Ctx};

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
    /// A run counts its own requests here; a single send was counted before it started.
    is_run: bool,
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

/// Keeps a download made for an agent on the hosts the workspace file lets agents reach.
struct Fence(Ceiling);

impl Guard for Fence {
    fn check(&self, request: &mut Request, redirected: bool) -> Result<Option<String>, Barred> {
        match self.0.lets_host(&request.url.host) && self.0.lets_method(&request.method) {
            true => Ok(None),
            false => Err(Barred {
                secret: String::new(),
                host: request.url.host_header(),
                redirected,
            }),
        }
    }
}

/// `None` when it is the user who downloads.
pub(crate) fn download_guard(ctx: &Ctx) -> Option<Arc<dyn Guard>> {
    let seat = ctx.agent.as_ref()?;
    Some(Arc::new(Fence(seat.ceiling.clone())))
}

/// For scripts run again on an old response, where nothing may go out.
struct Silent;

impl Guard for Silent {
    fn check(&self, request: &mut Request, redirected: bool) -> Result<Option<String>, Barred> {
        Err(beyond(request, redirected))
    }
}

fn beyond(request: &Request, redirected: bool) -> Barred {
    Barred {
        secret: String::new(),
        host: format!(
            "{}, beyond what this turn may send,",
            request.url.host_header()
        ),
        redirected,
    }
}

/// Holds a turn to its limits for the requests that were not counted before they started.
struct Counted {
    keeper: Arc<dyn Guard>,
    allowance: Arc<Allowance>,
}

impl Guard for Counted {
    fn check(&self, request: &mut Request, redirected: bool) -> Result<Option<String>, Barred> {
        let notice = self.keeper.check(request, redirected)?;
        let fits = redirected
            || (self.allowance.lets_method(&request.method).is_ok()
                && self.allowance.take(1).is_ok());
        match fits {
            true => Ok(notice),
            false => Err(beyond(request, redirected)),
        }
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
        let Some(seat) = &self.seat.0 else {
            return Some(keeper);
        };
        let guard: Arc<dyn Guard> = match source {
            Source::Request => Arc::new(AsAsked {
                keeper,
                seat: seat.clone(),
            }),
            _ => keeper,
        };
        let counted = match source {
            Source::Script | Source::Nested => true,
            Source::Request => self.is_run,
            // Steps of signing in for a request that is counted.
            Source::Login | Source::Token => false,
        };
        Some(match &seat.allowance {
            Some(allowance) if allowance.is_silent() => Arc::new(Silent),
            Some(allowance) if counted => Arc::new(Counted {
                keeper: guard,
                allowance: allowance.clone(),
            }),
            _ => guard,
        })
    }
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
            is_run: false,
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
        let waiting = unreviewed(ctx.db(), &ctx.space()?.id)?;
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
                pairs.extend(secrets.names().map(|name| (name.clone(), origin.clone())));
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
        is_run: target.is_none(),
    }))
}
