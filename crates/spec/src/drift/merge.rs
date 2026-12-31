//! Brings one request up to date, part by part. A part is taken from the specification when the
//! user never touched what it gave; where both changed something that matters, the user decides.

use std::collections::HashMap;

use apivo_store::{AuthDoc, BodyKind, Field, RequestDoc, UNKNOWN_MARK};
use serde_json::{Map, Value};

use super::{
    json::{self, Edit, Node, Step},
    mark,
    pair::same_operation,
};

/// Longest value shown when asking.
const SHOWN: usize = 2000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    Name,
    Description,
    Url,
    Auth,
    Param,
    PathParam,
    Header,
    Body,
    BodyKey,
    SavedBodies,
    Example,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Added,
    Removed,
    Changed,
    /// Whether it must be sent changed.
    Required,
}

/// One part of a request the specification would change.
#[derive(Clone, Debug)]
pub struct Part {
    pub key: String,
    pub area: Area,
    pub name: String,
    pub what: What,
    /// Both sides changed it, so it is only taken when the user says so.
    pub ask: bool,
    /// Only sample data or documentation differs.
    pub sample: bool,
    /// `None` when there is nothing there.
    pub mine: Option<String>,
    pub theirs: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decide {
    Take,
    /// Keep the user's and stop asking until the specification changes it again.
    Keep,
    /// Not looked at; it shows up again next time.
    Leave,
}

pub(super) struct Merged {
    pub doc: RequestDoc,
    pub mark: Map<String, Value>,
    pub parts: Vec<Part>,
    pub took: bool,
    pub kept: bool,
}

enum Old {
    Unknown,
    /// The specification did not have it.
    Absent,
    Is(String),
}

#[derive(PartialEq)]
enum Verdict {
    /// Nothing to do, or the user's version stands without asking.
    Keep,
    Auto,
    Ask,
}

/// `matters` is whether the specification's change is more than sample data.
fn judge(old: &Old, mine: Option<&str>, theirs: Option<&str>, matters: bool) -> Verdict {
    let ask = if matters { Verdict::Ask } else { Verdict::Keep };
    if mine == theirs {
        return Verdict::Keep;
    }
    match old {
        Old::Is(was) if theirs == Some(was.as_str()) => Verdict::Keep,
        Old::Is(was) if mine == Some(was.as_str()) => Verdict::Auto,
        // Deleted by the user: it stays deleted.
        Old::Is(_) if mine.is_none() => Verdict::Keep,
        Old::Is(_) if theirs.is_none() => Verdict::Ask,
        Old::Is(_) => ask,
        Old::Absent if theirs.is_none() => Verdict::Keep,
        Old::Absent if mine.is_none() => Verdict::Auto,
        Old::Absent | Old::Unknown => ask,
    }
}

struct Merging<'d> {
    old: Option<Map<String, Value>>,
    decide: &'d mut dyn FnMut(&Part) -> Decide,
    parts: Vec<Part>,
    /// Items of a list share their keys, so one answer covers them all.
    answered: HashMap<String, Decide>,
    mark: Map<String, Value>,
    took: bool,
    kept: bool,
}

impl Merging<'_> {
    fn old(&self, section: &str, name: Option<&str>) -> Old {
        let Some(old) = &self.old else {
            return Old::Unknown;
        };
        let value = match (old.get(section), name) {
            (Some(Value::Object(inside)), Some(name)) => match inside.get(name) {
                Some(value) => Some(value),
                None => return Old::Absent,
            },
            (value, None) => value,
            _ => None,
        };
        match value.and_then(Value::as_str) {
            Some(UNKNOWN_MARK) | None => Old::Unknown,
            Some(text) => Old::Is(text.to_owned()),
        }
    }

    /// Whether to take the specification's version of a part.
    fn settle(&mut self, verdict: Verdict, part: Part, section: &str, name: Option<&str>) -> bool {
        if verdict == Verdict::Keep {
            return false;
        }
        let part = Part {
            ask: verdict == Verdict::Ask,
            ..part
        };
        let decide = match self.answered.get(&part.key) {
            Some(known) => *known,
            None => {
                let decide = (self.decide)(&part);
                self.answered.insert(part.key.clone(), decide);
                self.parts.push(part);
                decide
            }
        };
        match decide {
            Decide::Take => self.took = true,
            Decide::Keep => self.kept = true,
            Decide::Leave => self.leave(section, name),
        }
        decide == Decide::Take
    }

    /// The mark of a part not looked at stays as it was, so it is offered again.
    fn leave(&mut self, section: &str, name: Option<&str>) {
        let was = match self.old(section, name) {
            Old::Unknown => Some(Value::from(UNKNOWN_MARK)),
            Old::Absent => None,
            Old::Is(text) => Some(Value::from(text)),
        };
        let slot = match name {
            None => Some(&mut self.mark),
            Some(_) => self.mark.get_mut(section).and_then(Value::as_object_mut),
        };
        let Some(slot) = slot else {
            return;
        };
        let key = name.unwrap_or(section);
        match was {
            Some(was) => slot.insert(key.to_owned(), was),
            None => slot.shift_remove(key),
        };
    }

    fn leave_section(&mut self, section: &str) {
        let old = self.old.as_ref().and_then(|old| old.get(section));
        let was = old.cloned().unwrap_or_else(|| UNKNOWN_MARK.into());
        self.mark.insert(section.to_owned(), was);
    }

    fn scalar(&mut self, section: &str, area: Area, matters: bool, sides: [String; 4]) -> bool {
        let [mine_print, theirs_print, mine, theirs] = sides;
        let old = self.old(section, None);
        let verdict = judge(&old, Some(&mine_print), Some(&theirs_print), matters);
        let part = Part {
            key: section.to_owned(),
            area,
            name: String::new(),
            what: What::Changed,
            ask: false,
            sample: !matters,
            mine: Some(cut(&mine)),
            theirs: Some(cut(&theirs)),
        };
        self.settle(verdict, part, section, None)
    }

    fn rows(&mut self, section: &str, area: Area, mine: &[Field], theirs: &[Field]) -> Vec<Field> {
        let (ours, given) = (mark::named(mine), mark::named(theirs));
        let find = |all: &[(String, &Field)], name: &str| {
            all.iter()
                .find(|one| one.0 == name)
                .map(|one| one.1.clone())
        };
        let mut out: Vec<(String, Field)> = vec![];
        for (name, row) in &ours {
            let other = find(&given, name);
            out.extend(
                self.row(section, area, name, Some((*row).clone()), other)
                    .map(|row| (name.clone(), row)),
            );
        }
        for (at, (name, row)) in given.iter().enumerate() {
            if find(&ours, name).is_some() {
                continue;
            }
            let Some(row) = self.row(section, area, name, None, Some((*row).clone())) else {
                continue;
            };
            let before = given[..at].iter().rev();
            let place = before
                .filter_map(|(earlier, _)| out.iter().position(|one| one.0 == *earlier))
                .next()
                .map_or(0, |found| found + 1);
            out.insert(place, (name.clone(), row));
        }
        out.into_iter().map(|one| one.1).collect()
    }

    fn row(
        &mut self,
        section: &str,
        area: Area,
        name: &str,
        mine: Option<Field>,
        theirs: Option<Field>,
    ) -> Option<Field> {
        let was = self.old(section, Some(name));
        let (flag, content) = match was {
            // A mark not written by the app may start with any letter, however wide.
            Old::Is(text) => match text.split_at_checked(1) {
                Some((flag, content)) => (Old::Is(flag.to_owned()), Old::Is(content.to_owned())),
                None => (Old::Unknown, Old::Unknown),
            },
            Old::Absent => (Old::Absent, Old::Absent),
            Old::Unknown => (Old::Unknown, Old::Unknown),
        };
        // Without a mark, a header the specification does not have is most likely the user's own.
        let matters = matches!(content, Old::Unknown)
            && match (&mine, &theirs) {
                (Some(_), None) => area != Area::Header,
                (None, Some(_)) => true,
                _ => false,
            };
        let print = |row: &Option<Field>| row.as_ref().map(mark::row_print);
        let (ours, given) = (print(&mine), print(&theirs));
        let verdict = judge(&content, ours.as_deref(), given.as_deref(), matters);
        let shown = |row: &Option<Field>| {
            row.as_ref()
                .map(|row| cut(row.value.as_deref().unwrap_or_default()))
        };
        let what = match (&mine, &theirs) {
            (None, _) => What::Added,
            (_, None) => What::Removed,
            _ => What::Changed,
        };
        let part = Part {
            key: format!("{section}/{name}"),
            area,
            name: name.to_owned(),
            what,
            ask: false,
            sample: what == What::Changed,
            mine: shown(&mine),
            theirs: shown(&theirs),
        };
        let takes = self.settle(verdict, part, section, Some(name));
        let (Some(mine_row), Some(theirs_row)) = (&mine, &theirs) else {
            return if takes { theirs } else { mine };
        };
        let mut row = match takes {
            true => Field {
                enabled: mine_row.enabled,
                ..theirs_row.clone()
            },
            false => mine_row.clone(),
        };
        let (ours, given) = (
            mark::required_print(mine_row),
            mark::required_print(theirs_row),
        );
        // Without a mark, only something newly required is worth asking about.
        let matters = !matches!(flag, Old::Unknown) || theirs_row.enabled;
        let verdict = judge(&flag, Some(ours), Some(given), matters);
        let part = Part {
            key: format!("{section}/{name}!"),
            area,
            name: name.to_owned(),
            what: What::Required,
            ask: false,
            sample: false,
            mine: Some(ours.to_owned()),
            theirs: Some(given.to_owned()),
        };
        let had = self.mark_of(section, name);
        if self.settle(verdict, part, section, Some(name)) {
            row.enabled = theirs_row.enabled;
        }
        // Leaving the flag must not also forget what was just taken of the content.
        if takes && let Some(had) = had {
            self.patch_row(section, name, had);
        }
        Some(row)
    }

    fn mark_of(&self, section: &str, name: &str) -> Option<String> {
        let found = self.mark.get(section)?.get(name)?;
        found.as_str().map(str::to_owned)
    }

    fn patch_row(&mut self, section: &str, name: &str, had: String) {
        let slot = self.mark.get_mut(section).and_then(Value::as_object_mut);
        let Some(value) = slot.and_then(|slot| slot.get_mut(name)) else {
            return;
        };
        let flag = value.as_str().and_then(|text| text.get(..1)).unwrap_or("+");
        *value = format!("{flag}{}", had.get(1..).unwrap_or_default()).into();
    }

    fn body(&mut self, mine: &RequestDoc, theirs: &RequestDoc, coarse: bool) -> RequestDoc {
        let mut out = mine.clone();
        if mine.body == theirs.body {
            return out;
        }
        let json = |doc: &RequestDoc| {
            (doc.body.kind == BodyKind::Json)
                .then(|| json::parse(&doc.body.text))
                .flatten()
        };
        let knows_keys = self.old.as_ref().is_none_or(|old| old.contains_key("keys"));
        let roots = (json(mine), json(theirs));
        if !coarse
            && knows_keys
            && let (Some(ours), Some(given)) = &roots
            && matches!(
                (&ours.kind, &given.kind),
                (json::Kind::Object(_), json::Kind::Object(_))
                    | (json::Kind::Array(_), json::Kind::Array(_))
            )
            && let Some(text) = self.keys(mine, theirs, ours, given)
        {
            out.body.text = text;
            return out;
        }
        // JSON that cannot be read cannot be woven either, so it is asked about.
        let broken = !coarse && mine.body.kind == BodyKind::Json && roots.0.is_none();
        let retyped = roots.0.as_ref().map(Node::letter) != roots.1.as_ref().map(Node::letter);
        let reshaped = match self.old("body", None) {
            Old::Is(print) => print.split(':').next() != Some(&*mark::shape(&theirs.body)),
            _ => mine.body.kind != theirs.body.kind,
        };
        let matters = broken || reshaped || (!coarse && retyped);
        let shown = |doc: &RequestDoc| match doc.body.text.is_empty() {
            true => serde_json::to_string(&doc.body).unwrap_or_default(),
            false => doc.body.text.clone(),
        };
        let sides = [
            mark::body_print(&mine.body),
            mark::body_print(&theirs.body),
            shown(mine),
            shown(theirs),
        ];
        if self.scalar("body", Area::Body, matters, sides) {
            out.body = theirs.body.clone();
        } else if self.answered.get("body") == Some(&Decide::Leave) {
            match self.old.as_ref().and_then(|old| old.get("keys")) {
                Some(keys) => drop(self.mark.insert("keys".into(), keys.clone())),
                None => drop(self.mark.shift_remove("keys")),
            }
        }
        out
    }

    /// The body with each key settled on its own. `None` when only what keys do not tell differs, such
    /// as the later items of a sample list, so that the body is one part.
    fn keys(
        &mut self,
        mine: &RequestDoc,
        theirs: &RequestDoc,
        ours: &Node,
        given: &Node,
    ) -> Option<String> {
        let was = match self.old("body", None) {
            Old::Is(print) => Some(print),
            _ => None,
        };
        let untouched = was.as_deref() == Some(&*mark::body_print(&mine.body));
        // The specification gave the same body as before, so there is nothing to bring in.
        if was.as_deref() == Some(&*mark::body_print(&theirs.body)) {
            return Some(mine.body.text.clone());
        }
        let mut walk = Walk {
            mine: &mine.body.text,
            theirs: &theirs.body.text,
            edits: vec![],
            left: false,
            untouched,
            open: false,
            settled: false,
        };
        self.walk(&mut walk, "", vec![], Some(ours), Some(given));
        // One mark covers the whole body, so it cannot say that only a part of it was settled.
        match (walk.open, walk.settled) {
            (true, true) => drop(self.mark.insert("body".into(), UNKNOWN_MARK.into())),
            (true, false) => self.leave("body", None),
            (false, _) => {}
        }
        // Nobody edited it: the new one as it is reads better than a patched old one.
        if untouched && !walk.left {
            return walk.settled.then(|| theirs.body.text.clone());
        }
        Some(json::apply(&mine.body.text, &walk.edits))
    }

    fn walk(
        &mut self,
        walk: &mut Walk,
        at: &str,
        path: Vec<Step>,
        mine: Option<&Node>,
        theirs: Option<&Node>,
    ) {
        use json::Kind::{Array, Object};
        match (mine.map(|node| &node.kind), theirs.map(|node| &node.kind)) {
            (Some(Object(ours)), Some(Object(given))) => {
                let added = given
                    .iter()
                    .filter(|one| ours.iter().all(|own| own.0 != one.0));
                for (name, ..) in ours.iter().chain(added) {
                    let mut next = path.clone();
                    next.push(Step::Name(name.clone()));
                    self.walk(
                        walk,
                        &mark::pointer(at, name),
                        next,
                        mine.and_then(|node| node.member(name)),
                        theirs.and_then(|node| node.member(name)),
                    );
                }
                return;
            }
            (Some(Array(ours)), Some(Array(given))) if !given.is_empty() => {
                // Later items are told from a user's own only by what the first was given, which says
                // nothing about a list nobody touched.
                let known = if walk.untouched { 1 } else { ours.len() };
                for (index, item) in ours.iter().enumerate().take(known) {
                    let mut next = path.clone();
                    next.push(Step::Item(index));
                    let at = format!("{at}/*");
                    self.walk(walk, &at, next, Some(item), given.first());
                }
                return;
            }
            _ => {}
        }
        let was = self.old("keys", Some(at));
        let ours = mine.map(|node| mark::key_print(node, walk.mine));
        let given = theirs.map(|node| mark::key_print(node, walk.theirs));
        let type_of = |node: Option<&Node>| node.map(Node::letter);
        let matters = match (&was, type_of(mine), type_of(theirs)) {
            (Old::Is(print), _, Some(new)) => !print.starts_with(new),
            // A variable may stand for any type.
            (_, Some('v'), Some(_)) => false,
            (_, old, new) => old != new,
        };
        let verdict = judge(&was, ours.as_deref(), given.as_deref(), matters);
        let raw = |node: Option<&Node>, text: &str| node.map(|node| cut(&json::lifted(node, text)));
        let what = match (mine, theirs) {
            (None, _) => What::Added,
            (_, None) => What::Removed,
            _ => What::Changed,
        };
        let name = at.trim_start_matches('/').replace('/', ".");
        let part = Part {
            key: format!("body{at}"),
            area: Area::BodyKey,
            name,
            what,
            ask: false,
            sample: what == What::Changed && !matters,
            mine: raw(mine, walk.mine),
            theirs: raw(theirs, walk.theirs),
        };
        if verdict == Verdict::Keep {
            walk.left |= ours != given;
            return;
        }
        let key = part.key.clone();
        let takes = self.settle(verdict, part, "keys", Some(at));
        let is_open = self.answered.get(&key) == Some(&Decide::Leave);
        walk.open |= is_open;
        walk.settled |= !is_open;
        if !takes {
            walk.left = true;
            return;
        }
        match (mine, theirs, path.split_last()) {
            (Some(_), Some(new), _) => {
                walk.edits
                    .push(Edit::Replace(path, json::lifted(new, walk.theirs)));
            }
            (Some(_), None, _) => walk.edits.push(Edit::Remove(path)),
            (None, Some(new), Some((Step::Name(name), holder))) => walk.edits.push(Edit::Insert(
                holder.to_vec(),
                name.clone(),
                json::lifted(new, walk.theirs),
            )),
            _ => {}
        }
    }

    fn examples(&mut self, mine: &RequestDoc, theirs: &RequestDoc) -> RequestDoc {
        let mut out = mine.clone();
        let (ours, given) = (
            mark::named_examples(&mine.examples),
            mark::named_examples(&theirs.examples),
        );
        let added = given
            .iter()
            .filter(|one| ours.iter().all(|own| own.0 != one.0));
        out.examples = vec![];
        for (name, _) in ours.iter().chain(added) {
            let own = ours.iter().find(|one| one.0 == *name).map(|one| one.1);
            let new = given.iter().find(|one| one.0 == *name).map(|one| one.1);
            let prints = (own.map(mark::example_print), new.map(mark::example_print));
            let was = self.old("examples", Some(name));
            let verdict = judge(&was, prints.0.as_deref(), prints.1.as_deref(), false);
            let what = match (own, new) {
                (None, _) => What::Added,
                (_, None) => What::Removed,
                _ => What::Changed,
            };
            let part = Part {
                key: format!("examples/{name}"),
                area: Area::Example,
                name: own.or(new).map(|one| one.name.clone()).unwrap_or_default(),
                what,
                ask: false,
                sample: true,
                mine: own.map(|one| cut(&one.response.body)),
                theirs: new.map(|one| cut(&one.response.body)),
            };
            if !self.settle(verdict, part, "examples", Some(name)) {
                out.examples.extend(own.cloned());
                continue;
            }
            out.examples.extend(new.map(|new| {
                let mut new = new.clone();
                // The user's mark on it, such as the baseline to compare with, stays.
                if let Some(own) = own {
                    new.id.clone_from(&own.id);
                    new.baseline = own.baseline;
                    new.rules = own.rules.clone();
                }
                new
            }));
        }
        out
    }
}

struct Walk<'t> {
    mine: &'t str,
    theirs: &'t str,
    edits: Vec<Edit>,
    /// The body is still as the specification gave it.
    untouched: bool,
    /// Something of the user's was left standing.
    left: bool,
    /// Something is still to be offered again.
    open: bool,
    settled: bool,
}

fn cut(text: &str) -> String {
    match text.char_indices().nth(SHOWN) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_owned(),
    }
}

/// Names of the `:name` parts of an address, in order.
fn path_names(url: &str) -> Vec<&str> {
    url.split('/')
        .filter_map(|part| part.strip_prefix(':'))
        .map(|name| name.split('.').next().unwrap_or(name))
        .collect()
}

/// A path parameter renamed by the specification keeps the value the user gave it: matched by its
/// place in the address.
fn rename_path_params(
    doc: &mut RequestDoc,
    mut marks: Option<&mut Map<String, Value>>,
    url: &str,
) -> bool {
    let (before, after) = (path_names(&doc.url), path_names(url));
    if before.len() != after.len() {
        return false;
    }
    let renames: Vec<(String, String)> = before
        .iter()
        .zip(&after)
        .filter(|(one, other)| one != other && !before.contains(other))
        .map(|(one, other)| ((*one).to_owned(), (*other).to_owned()))
        .collect();
    for (from, to) in &renames {
        for row in doc.path_params.iter_mut().filter(|row| row.name == *from) {
            row.name.clone_from(to);
        }
        let section = marks.as_mut().and_then(|marks| marks.get_mut("pathParams"));
        if let Some(section) = section.and_then(Value::as_object_mut)
            && let Some(mark) = section.shift_remove(from)
        {
            section.insert(to.clone(), mark);
        }
    }
    !renames.is_empty()
}

fn auth_kind(auth: Option<&AuthDoc>) -> String {
    auth.map_or("inherit", |auth| &auth.kind).to_owned()
}

/// Two versions of a part: what each fingerprints as, and what each reads as.
fn sides(mine: &str, theirs: &str) -> [String; 4] {
    [
        mark::hash(mine),
        mark::hash(theirs),
        mine.to_owned(),
        theirs.to_owned(),
    ]
}

/// `old` is what the specification gave when something was last taken, `None` when the request
/// never came from one.
pub(super) fn merge_request(
    mine: &RequestDoc,
    theirs: &RequestDoc,
    old: Option<&Map<String, Value>>,
    coarse: bool,
    decide: &mut dyn FnMut(&Part) -> Decide,
) -> Merged {
    let without = old.is_none();
    let mut merging = Merging {
        old: old.cloned(),
        decide,
        parts: vec![],
        answered: HashMap::new(),
        mark: mark::mark(theirs, coarse),
        took: false,
        kept: false,
    };
    let mut out = mine.clone();
    // The address goes first: taking it may rename path parameters before they are compared.
    let shown = |doc: &RequestDoc| format!("{} {}", doc.method, doc.url);
    // Without a mark, whose server the user sends to is their own business: only the method and
    // path count.
    let [ours, given] = match without && same_operation(mine, theirs) {
        true => [String::new(), String::new()],
        false => [mine, theirs].map(mark::url_print),
    };
    if merging.scalar(
        "url",
        Area::Url,
        true,
        [ours, given, shown(mine), shown(theirs)],
    ) {
        merging.took |= rename_path_params(&mut out, merging.old.as_mut(), &theirs.url);
        out.method.clone_from(&theirs.method);
        out.url.clone_from(&theirs.url);
    }
    if merging.scalar("name", Area::Name, false, sides(&mine.name, &theirs.name)) {
        out.name.clone_from(&theirs.name);
    }
    let text = sides(&mine.description, &theirs.description);
    if merging.scalar("description", Area::Description, false, text) {
        out.description.clone_from(&theirs.description);
    }
    let kinds = [mine, theirs].map(|doc| auth_kind(doc.auth.as_ref()));
    let [ours, given] = match without {
        true => kinds.clone(),
        false => [mine, theirs].map(|doc| mark::hash_of(&doc.auth)),
    };
    let [mine_kind, theirs_kind] = kinds;
    if merging.scalar(
        "auth",
        Area::Auth,
        true,
        [ours, given, mine_kind, theirs_kind],
    ) {
        out.auth.clone_from(&theirs.auth);
    }
    let params = merging.rows("params", Area::Param, &out.params, &theirs.params);
    // An address the user keeps with other parameter names keeps its parameters too.
    let path = match path_names(&out.url) == path_names(&theirs.url) || without {
        true => merging.rows(
            "pathParams",
            Area::PathParam,
            &out.path_params,
            &theirs.path_params,
        ),
        false => {
            merging.leave_section("pathParams");
            out.path_params.clone()
        }
    };
    let headers = merging.rows("headers", Area::Header, &out.headers, &theirs.headers);
    (out.params, out.path_params, out.headers) = (params, path, headers);
    out.body = merging.body(&out, theirs, coarse).body;
    let saved = |doc: &RequestDoc| serde_json::to_string(&doc.saved_bodies).unwrap_or_default();
    let [one, other] = [saved(mine), saved(theirs)];
    if merging.scalar("bodies", Area::SavedBodies, false, sides(&one, &other)) {
        out.saved_bodies.clone_from(&theirs.saved_bodies);
    }
    out.examples = merging.examples(&out, theirs).examples;
    Merged {
        doc: out,
        mark: merging.mark,
        parts: merging.parts,
        took: merging.took,
        kept: merging.kept,
    }
}
