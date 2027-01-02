//! What an API specification changed since a collection last took from it, and how to take it.
//! Everything here is worked out from the two trees: no files are read and nothing is sent.

#[cfg(test)]
mod any_change;
mod json;
mod mark;
mod merge;
mod pair;
#[cfg(test)]
mod tests;

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    sync::Arc,
};

use apivo_store::{CollectionSpec, Doc, RequestDoc, RequestSpec, Tree};
use serde_json::{Map, Value};

pub use merge::{Area, Decide, Part, What};

use self::{
    merge::{Merged, merge_request},
    pair::{Side, pair},
};

/// What the user picked, by the numbers of the changes.
#[derive(Clone, Debug, Default)]
pub struct Choices {
    /// Updates and new requests to bring in; for a decision, use the specification.
    pub take: BTreeSet<u32>,
    /// Decisions settled by keeping what the collection has.
    pub keep: BTreeSet<u32>,
    /// New operations not to be offered again.
    pub leave_out: BTreeSet<u32>,
    /// Requests the user matched: the operation and the request ID.
    pub matches: Vec<(String, String)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    Update,
    /// One part both sides changed.
    Decision,
    New,
    /// The specification no longer has it. Nothing is ever removed for this.
    Gone,
    /// Which request this operation is cannot be told.
    Match,
}

#[derive(Clone, Debug)]
pub struct Change {
    pub n: u32,
    pub kind: ChangeKind,
    /// The request, empty for one that does not exist yet.
    pub id: String,
    /// The operation, empty when there is none any more.
    pub at: String,
    pub name: String,
    pub method: String,
    pub parts: Vec<Part>,
    /// Folders a new request goes into.
    pub folders: Vec<String>,
    pub before: Option<RequestDoc>,
    pub after: Option<RequestDoc>,
    /// Requests that may be the operation: ID, name and address.
    pub candidates: Vec<(String, String, String)>,
}

impl Change {
    /// Only sample data or documentation: nothing a caller of the API has to care about.
    pub fn is_sample(&self) -> bool {
        self.kind == ChangeKind::Update && self.parts.iter().all(|part| part.sample)
    }
}

/// A request to be added, with the folders around it in the specification.
#[derive(Clone, Debug)]
pub struct Added {
    pub folders: Vec<(String, Arc<Doc>)>,
    pub tree: Tree,
}

#[derive(Debug, Default)]
pub struct Comparison {
    pub changes: Vec<Change>,
    /// The specification sends to other servers than the last time. Nothing is changed for this.
    pub servers_changed: bool,
    /// Requests that match an operation and have nothing to take.
    pub unchanged: usize,
    /// Requests to write, as the choices leave them.
    pub updates: Vec<(String, RequestDoc)>,
    pub adds: Vec<Added>,
    /// Those among `updates` that got something from the specification.
    pub updated: BTreeSet<String>,
    /// The record of the collection after the choices.
    pub record: CollectionSpec,
    /// Whether the collection is done with this document: something was chosen, or nothing was left
    /// to choose.
    pub settles: bool,
}

struct Given<'a> {
    requests: Vec<Side<'a>>,
    folders: Vec<Vec<(String, Arc<Doc>)>>,
}

fn requests_of<'a>(tree: &'a Tree, folders: &mut Vec<(String, Arc<Doc>)>, out: &mut Given<'a>) {
    for child in &tree.children {
        match child.doc.as_ref() {
            Doc::Request(doc) => {
                out.requests.push(Side {
                    id: &child.id,
                    doc,
                    spec: RequestSpec::of(&doc.extra),
                });
                out.folders.push(folders.clone());
            }
            Doc::Folder(_) => {
                folders.push((child.id.clone(), child.doc.clone()));
                requests_of(child, folders, out);
                folders.pop();
            }
            _ => {}
        }
    }
}

fn given(tree: &Tree) -> Given<'_> {
    let mut out = Given {
        requests: vec![],
        folders: vec![],
    };
    requests_of(tree, &mut vec![], &mut out);
    out
}

fn record_of(tree: &Tree) -> CollectionSpec {
    match tree.doc.as_ref() {
        Doc::Collection(doc) => CollectionSpec::of(&doc.extra).unwrap_or_default(),
        _ => CollectionSpec::default(),
    }
}

/// The server variable the import gives every collection.
fn server_of(tree: &Tree) -> String {
    let Doc::Collection(doc) = tree.doc.as_ref() else {
        return String::new();
    };
    let server = doc.variables.iter().find(|one| one.name == "baseUrl");
    let value = server.and_then(|one| one.value.as_ref()?.as_str());
    value.unwrap_or_default().to_owned()
}

fn seen(spec: Option<&RequestSpec>) -> Option<Map<String, Value>> {
    serde_json::from_str(&spec?.seen).ok()
}

/// Calls the API makes to the user have one fingerprint for the whole body.
fn is_coarse(at: &str) -> bool {
    at.starts_with("webhook ") || at.starts_with("callback ")
}

/// A request and its operation, merged once with every answer given by `decide`.
fn merged(mine: &Side, theirs: &Side, decide: &mut dyn FnMut(&Part) -> Decide) -> (Merged, bool) {
    let at = theirs.spec.as_ref().map_or("", |spec| &spec.at);
    // A request marked before but whose mark cannot be read is unknown, never untouched.
    let old = seen(mine.spec.as_ref());
    let mut done = merge_request(mine.doc, theirs.doc, old.as_ref(), is_coarse(at), decide);
    let spec = RequestSpec {
        seen: Value::Object(std::mem::take(&mut done.mark)).to_string(),
        ..theirs.spec.clone().unwrap_or_default()
    };
    spec.put(&mut done.doc.extra);
    let is_new = old.is_none();
    (done, is_new)
}

/// Lists what differs, and works out what `choices` would write. `current` is the collection as it
/// is, `fresh` the same specification imported anew.
pub fn compare(current: &Tree, fresh: &Tree, choices: &Choices) -> Comparison {
    let record = record_of(current);
    let fresh_record = record_of(fresh);
    let (mine, theirs) = (given(current), given(fresh));
    let pairs = pair(
        &mine.requests,
        &theirs.requests,
        &choices.matches,
        &record.left_out,
    );
    let server = server_of(fresh);
    let mut out = Comparison {
        servers_changed: !record.servers.is_empty() && record.servers != server,
        record: CollectionSpec {
            hash: fresh_record.hash,
            servers: server,
            ..record.clone()
        },
        ..Comparison::default()
    };
    let mut numbers = 0..;
    let mut next = || numbers.next().unwrap_or_default() + 1;
    for (own, new) in &pairs.pairs {
        let (side, other) = (&mine.requests[*own], &theirs.requests[*new]);
        let change = |n, kind, parts, after| Change {
            n,
            kind,
            id: side.id.to_owned(),
            at: other
                .spec
                .as_ref()
                .map_or_else(String::new, |spec| spec.at.clone()),
            name: side.doc.name.clone(),
            method: side.doc.method.clone(),
            parts,
            folders: vec![],
            before: Some(side.doc.clone()),
            after: Some(after),
            candidates: vec![],
        };
        // Listing supposes a changed address is taken, so renamed path parameters are matched.
        let (listed, unmarked) = merged(side, other, &mut |part| match part.ask {
            true if part.area != Area::Url => Decide::Leave,
            _ => Decide::Take,
        });
        // The variables of a new path mean nothing without it, so they go the way its question goes.
        let asks_url = listed
            .parts
            .iter()
            .any(|part| part.ask && part.area == Area::Url);
        let follows: HashSet<String> = match asks_url {
            true => {
                let (without, _) = merged(side, other, &mut |_| Decide::Leave);
                let stands = |part: &&Part| without.parts.iter().any(|one| one.key == part.key);
                let variables = listed
                    .parts
                    .iter()
                    .filter(|one| one.area == Area::PathParam);
                variables
                    .filter(|part| !stands(part))
                    .map(|part| part.key.clone())
                    .collect()
            }
            false => HashSet::new(),
        };
        let (asked, auto): (Vec<Part>, Vec<Part>) = listed
            .parts
            .iter()
            .filter(|part| !follows.contains(&part.key))
            .cloned()
            .partition(|part| part.ask);
        if asked.is_empty() && auto.is_empty() {
            out.unchanged += 1;
        }
        let mut answers: HashMap<String, Decide> = HashMap::new();
        let mut update = None;
        if !auto.is_empty() {
            let n = next();
            let takes = choices.take.contains(&n);
            update = Some(takes);
            let (preview, _) = merged(side, other, &mut |part| match part.ask {
                true => Decide::Leave,
                false => Decide::Take,
            });
            out.changes
                .push(change(n, ChangeKind::Update, auto, preview.doc));
        }
        for part in asked {
            let n = next();
            let answer = if choices.take.contains(&n) {
                Decide::Take
            } else if choices.keep.contains(&n) {
                Decide::Keep
            } else {
                Decide::Leave
            };
            answers.insert(part.key.clone(), answer);
            let with = |one: &Part| part.area == Area::Url && follows.contains(&one.key);
            let (preview, _) = merged(
                side,
                other,
                &mut |one| match one.key == part.key || with(one) {
                    true => Decide::Take,
                    false => Decide::Leave,
                },
            );
            if part.area == Area::Url {
                answers.extend(follows.iter().map(|key| (key.clone(), answer)));
            }
            out.changes
                .push(change(n, ChangeKind::Decision, vec![part], preview.doc));
        }
        let takes = update == Some(true);
        let (done, _) = merged(side, other, &mut |part| match part.ask {
            _ if answers.contains_key(&part.key) => answers[&part.key],
            true => Decide::Leave,
            false if takes => Decide::Take,
            false => Decide::Leave,
        });
        // A request without a mark and with nothing open gets one, so the next change to the
        // specification is told apart from what the user wrote.
        // So does one the user matched by hand, or the same would be asked at every comparison.
        let is_matched = choices.matches.iter().any(|(_, id)| id == side.id);
        let adopts = unmarked && (is_matched || listed.parts.is_empty());
        if done.took || done.kept || adopts {
            if done.took {
                out.updated.insert(side.id.to_owned());
            }
            out.updates.push((side.id.to_owned(), done.doc));
        }
    }
    for new in &pairs.new {
        let other = &theirs.requests[*new];
        let at = other
            .spec
            .as_ref()
            .map_or_else(String::new, |spec| spec.at.clone());
        let n = next();
        let folders = &theirs.folders[*new];
        out.changes.push(Change {
            n,
            kind: ChangeKind::New,
            id: String::new(),
            at: at.clone(),
            name: other.doc.name.clone(),
            method: other.doc.method.clone(),
            parts: vec![],
            folders: folders.iter().map(|one| one.1.name().to_owned()).collect(),
            before: None,
            after: Some(other.doc.clone()),
            candidates: vec![],
        });
        if choices.leave_out.contains(&n) {
            out.record.left_out.push(at);
        } else if choices.take.contains(&n) {
            out.adds.push(Added {
                folders: folders.clone(),
                tree: Tree {
                    id: other.id.to_owned(),
                    doc: Arc::new(Doc::Request(Box::new(other.doc.clone()))),
                    children: vec![],
                },
            });
        }
    }
    for own in &pairs.gone {
        let side = &mine.requests[*own];
        out.changes.push(Change {
            n: next(),
            kind: ChangeKind::Gone,
            id: side.id.to_owned(),
            at: side
                .spec
                .as_ref()
                .map_or_else(String::new, |spec| spec.at.clone()),
            name: side.doc.name.clone(),
            method: side.doc.method.clone(),
            parts: vec![],
            folders: vec![],
            before: Some(side.doc.clone()),
            after: None,
            candidates: vec![],
        });
    }
    for (new, candidates) in &pairs.choose {
        let other = &theirs.requests[*new];
        out.changes.push(Change {
            n: next(),
            kind: ChangeKind::Match,
            id: String::new(),
            at: other
                .spec
                .as_ref()
                .map_or_else(String::new, |spec| spec.at.clone()),
            name: other.doc.name.clone(),
            method: other.doc.method.clone(),
            parts: vec![],
            folders: vec![],
            before: None,
            after: Some(other.doc.clone()),
            candidates: candidates
                .iter()
                .map(|own| {
                    let side = &mine.requests[*own];
                    (
                        side.id.to_owned(),
                        side.doc.name.clone(),
                        side.doc.url.clone(),
                    )
                })
                .collect(),
        });
    }
    // Looking and taking nothing leaves the document as different as it was.
    let is_offered = out.changes.iter().any(|one| one.kind != ChangeKind::Gone);
    let is_chosen = [&choices.take, &choices.keep, &choices.leave_out]
        .iter()
        .any(|numbers| !numbers.is_empty());
    out.settles = is_chosen || !is_offered;
    if !out.settles {
        out.record = record;
    }
    out
}

/// Marks one imported request with the operation it was made from.
pub(crate) fn stamp(doc: &mut RequestDoc, at: String, operation: &str) {
    let seen = mark::mark(doc, is_coarse(&at));
    RequestSpec {
        at,
        operation: operation.to_owned(),
        seen: Value::Object(seen).to_string(),
    }
    .put(&mut doc.extra);
}
