use std::{collections::HashSet, ops::Range, sync::Arc};

use s1post_core::Auth;
use s1post_model::{CallDef, Collection, Event, Folder, Item, Listen, Node, RequestDef, Settings};
use s1post_script::Phase;

/// Which requests run, in which order.
///
/// Each entry is an ID, a name, or a path like `Folder/Subfolder/Request`. Choosing a folder chooses
/// every request in it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Selection {
    #[default]
    All,
    /// Runs in collection order, each request once.
    Only(Vec<String>),
    /// Runs in the written order, repeats allowed.
    InOrder(Vec<String>),
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum PlanError {
    #[error("no folder or request is named \"{0}\"")]
    NotFound(String),
    #[error("the collection has no request to run")]
    Empty,
}

/// Which request an event belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemInfo {
    pub id: String,
    pub name: String,
    /// Collection name, then folders from the outside in.
    pub parents: Vec<String>,
    /// Position of the request in [`items`]. The ID cannot be used, since hand-merged files may repeat it.
    pub index: usize,
}

/// A request with everything it inherits.
#[derive(Clone, Debug)]
pub(crate) struct Step {
    pub info: Arc<ItemInfo>,
    pub request: RequestDef,
    /// Set for non-HTTP items; `request` then carries its address, headers and auth.
    pub call: Option<Arc<CallDef>>,
    /// Only used when the request has no auth of its own.
    pub inherited_auth: Option<Auth>,
    /// Tree position of where `inherited_auth` is declared.
    pub auth_owner: String,
    pub settings: Settings,
    /// The collection's scripts first, the request's last.
    pub scripts: Vec<StepScript>,
}

#[derive(Clone, Debug)]
pub(crate) struct StepScript {
    pub phase: Phase,
    pub source: Arc<str>,
    /// Name of the collection, folder or request holding this script.
    pub owner: String,
}

/// Every request of the collection in tree order, and everything the user can name.
#[derive(Default)]
pub(crate) struct Plan {
    pub steps: Vec<Step>,
    targets: Vec<Target>,
}

/// A folder or request.
struct Target {
    id: Option<String>,
    name: String,
    path: String,
    /// Positions of the requests inside. They are always adjacent.
    steps: Range<usize>,
}

impl Plan {
    pub fn new(collection: &Collection) -> Self {
        let root = Level {
            parents: vec![collection.name.clone()],
            auth: collection.auth.clone(),
            auth_owner: String::new(),
            settings: collection.settings.clone(),
            scripts: scripts(&collection.events, &collection.name),
            position: String::new(),
        };
        let mut plan = Self::default();
        root.walk(&collection.nodes, &mut plan);
        plan
    }
}

/// Positions in [`items`] of the requests each iteration runs. Reports a mistyped name before
/// anything is sent.
pub fn places(collection: &Collection, selection: &Selection) -> Result<Vec<usize>, PlanError> {
    select(&Plan::new(collection), selection).map(|(order, _)| order)
}

/// Every request in tree order.
pub fn items(collection: &Collection) -> Vec<&Item> {
    fn gather<'a>(nodes: &'a [Node], all: &mut Vec<&'a Item>) {
        for node in nodes {
            match node {
                Node::Folder(folder) => gather(&folder.nodes, all),
                Node::Item(item) => all.push(item),
            }
        }
    }
    let mut all = vec![];
    gather(&collection.nodes, &mut all);
    all
}

/// What one level passes down to the next.
struct Level {
    parents: Vec<String>,
    auth: Option<Auth>,
    auth_owner: String,
    settings: Settings,
    scripts: Vec<StepScript>,
    position: String,
}

impl Level {
    fn walk(&self, nodes: &[Node], plan: &mut Plan) {
        for (index, node) in nodes.iter().enumerate() {
            let position = format!("{}/{index}", self.position);
            let at = plan.targets.len();
            let first = plan.steps.len();
            let (id, name) = match node {
                Node::Folder(folder) => (folder.id.clone(), &folder.name),
                Node::Item(item) => (item.id.clone().or(Some(position.clone())), &item.name),
            };
            plan.targets.push(Target {
                id,
                name: name.clone(),
                path: [&self.parents[1..], std::slice::from_ref(name)]
                    .concat()
                    .join("/"),
                steps: first..first,
            });
            match node {
                Node::Folder(folder) => self.enter(folder, position).walk(&folder.nodes, plan),
                Node::Item(item) => plan.steps.push(self.step(item, position, first)),
            }
            plan.targets[at].steps.end = plan.steps.len();
        }
    }

    fn enter(&self, folder: &Folder, position: String) -> Level {
        let (auth, auth_owner) = match &folder.auth {
            Some(auth) => (Some(auth.clone()), position.clone()),
            None => (self.auth.clone(), self.auth_owner.clone()),
        };
        Level {
            parents: [&self.parents[..], std::slice::from_ref(&folder.name)].concat(),
            auth,
            auth_owner,
            settings: folder.settings.over(&self.settings),
            scripts: self.scripts_with(&folder.events, &folder.name),
            position,
        }
    }

    fn step(&self, item: &Item, position: String, index: usize) -> Step {
        Step {
            info: Arc::new(ItemInfo {
                // Old files may lack IDs. The tree position works since it is stable during a run.
                id: item.id.clone().unwrap_or(position),
                name: item.name.clone(),
                parents: self.parents.clone(),
                index,
            }),
            request: item.request.clone(),
            call: item.call.clone().map(Arc::new),
            inherited_auth: self.auth.clone(),
            auth_owner: self.auth_owner.clone(),
            settings: item.settings.over(&self.settings),
            scripts: self.scripts_with(&item.events, &item.name),
        }
    }

    fn scripts_with(&self, events: &[Event], owner: &str) -> Vec<StepScript> {
        let mut all = self.scripts.clone();
        all.extend(scripts(events, owner));
        all
    }
}

fn scripts(events: &[Event], owner: &str) -> Vec<StepScript> {
    events
        .iter()
        .filter(|event| !event.disabled && !event.source.trim().is_empty())
        .filter_map(|event| {
            let phase = match event.listen {
                Listen::PreRequest => Phase::PreRequest,
                Listen::Test => Phase::Test,
                Listen::Other(_) => return None,
            };
            Some(StepScript {
                phase,
                source: event.source.as_str().into(),
                owner: owner.to_owned(),
            })
        })
        .collect()
}

/// Positions in `plan.steps` that will run, with notes when a chosen name is not what the user expects.
pub(crate) fn select(
    plan: &Plan,
    selection: &Selection,
) -> Result<(Vec<usize>, Vec<String>), PlanError> {
    let mut notes = vec![];
    let mut gather = |keys: &[String]| -> Result<Vec<usize>, PlanError> {
        let mut chosen = vec![];
        for key in keys {
            let (target, others) =
                find(plan, key).ok_or_else(|| PlanError::NotFound(key.clone()))?;
            if others > 0 {
                notes.push(format!(
                    "{} places are named \"{key}\"; only the first one runs. Use the full path or \
                     the ID to choose another",
                    others + 1
                ));
            }
            if target.steps.is_empty() {
                notes.push(format!("folder \"{key}\" has no requests"));
            }
            chosen.extend(target.steps.clone());
        }
        Ok(chosen)
    };
    let chosen = match selection {
        Selection::All => (0..plan.steps.len()).collect(),
        Selection::InOrder(keys) => gather(keys)?,
        Selection::Only(keys) => {
            let mut chosen = gather(keys)?;
            chosen.sort_unstable();
            chosen.dedup();
            chosen
        }
    };
    // Naming an empty folder is not an error.
    if chosen.is_empty() && notes.is_empty() {
        return Err(PlanError::Empty);
    }
    Ok((chosen, notes))
}

/// Every request inside these places. Unknown names are ignored.
pub(crate) fn chosen(plan: &Plan, keys: &[String]) -> HashSet<usize> {
    let found = keys.iter().filter_map(|key| find(plan, key));
    found.flat_map(|(target, _)| target.steps.clone()).collect()
}

/// ID beats name, name beats path; within a kind the first wins. Also returns how many other places
/// match.
fn find<'a>(plan: &'a Plan, key: &str) -> Option<(&'a Target, usize)> {
    let first = |matches: &dyn Fn(&Target) -> bool| {
        let mut found = plan.targets.iter().filter(|target| matches(target));
        Some((found.next()?, found.count()))
    };
    first(&|target| target.id.as_deref() == Some(key))
        .or_else(|| first(&|target| target.name == key))
        .or_else(|| first(&|target| target.path == key))
}

/// The request a script points at: by ID first, then by name, the last one when names repeat. An empty
/// name points at nothing, even if a request has no name.
pub(crate) fn find_next(steps: &[Step], order: &[usize], key: &str) -> Option<usize> {
    if key.is_empty() {
        return None;
    }
    let last = |matches: &dyn Fn(&ItemInfo) -> bool| {
        order.iter().rposition(|&index| matches(&steps[index].info))
    };
    last(&|info| info.id == key).or_else(|| last(&|info| info.name == key))
}

/// How many different requests carry this name.
pub(crate) fn count_named(steps: &[Step], order: &[usize], name: &str) -> usize {
    let named = order
        .iter()
        .filter(|&&index| steps[index].info.name == name);
    named.collect::<HashSet<_>>().len()
}

#[cfg(test)]
mod tests;
