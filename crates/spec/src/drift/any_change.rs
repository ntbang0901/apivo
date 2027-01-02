//! What must hold for any request, any edit of the user and any newer document.

use std::{collections::BTreeSet, sync::Arc};

use apivo_store::{
    BodyKind, CollectionDoc, CollectionSpec, Doc, Field, RequestDoc, RequestSpec, Tree,
};
use serde_json::{Map, Value, json};

use super::*;

/// Enough to meet every rule many times over in a debug build.
const ROUNDS: u64 = 200;

/// The same rolls every time, so a failure can be looked into.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % sides
    }

    fn json(&mut self, depth: u64) -> Value {
        match self.roll(if depth > 1 { 5 } else { 9 }) {
            0 => json!("mèo 🐈"),
            1 => json!(self.roll(3)),
            2 => json!(self.roll(2) == 0),
            3 => Value::Null,
            4 => json!(["", "a", "b/c~d", "\"\n"][self.roll(4) as usize]),
            5 => Value::Array((0..self.roll(3)).map(|_| self.json(depth + 1)).collect()),
            _ => self.object(depth),
        }
    }

    fn object(&mut self, depth: u64) -> Value {
        let names = ["id", "tên", "a/b", "x~y", "list"];
        let picked = names.iter().filter(|_| self.roll(3) > 0);
        let picked: Vec<_> = picked.collect();
        let made = picked
            .into_iter()
            .map(|name| ((*name).to_owned(), self.json(depth + 1)));
        Value::Object(made.collect())
    }

    /// The same value with a few places changed.
    fn turned(&mut self, value: &Value, depth: u64) -> Value {
        match value {
            Value::Object(map) => {
                let mut out = Map::new();
                for (name, inside) in map {
                    match self.roll(8) {
                        0 => {}
                        1 => drop(out.insert(name.clone(), self.json(depth + 1))),
                        _ => drop(out.insert(name.clone(), self.turned(inside, depth + 1))),
                    }
                }
                if self.roll(4) == 0 {
                    out.insert("thêm".into(), self.json(depth + 1));
                }
                Value::Object(out)
            }
            Value::Array(items) if !items.is_empty() && self.roll(5) > 0 => Value::Array(
                items
                    .iter()
                    .map(|one| self.turned(one, depth + 1))
                    .collect(),
            ),
            _ if self.roll(4) == 0 => self.json(depth),
            other => other.clone(),
        }
    }

    fn rows(&mut self, old: &[Field]) -> Vec<Field> {
        let mut out: Vec<Field> = vec![];
        for row in old {
            let mut row = row.clone();
            match self.roll(8) {
                0 => continue,
                1 => row.value = Some(format!("v{}", self.roll(3))),
                2 => row.enabled = !row.enabled,
                3 => row.description = "khác".into(),
                _ => {}
            }
            out.push(row);
        }
        for _ in 0..self.roll(3) {
            let name = ["a", "b", "a", "tên"][self.roll(4) as usize];
            out.push(Field::new(name, "new"));
        }
        out
    }

    fn turn(&mut self, doc: &RequestDoc) -> RequestDoc {
        let mut out = doc.clone();
        if self.roll(4) == 0 {
            out.name = format!("name {}", self.roll(3));
        }
        if self.roll(4) == 0 {
            out.description = format!("text {}", self.roll(3));
        }
        match self.roll(8) {
            0 => {
                out.url = "{{baseUrl}}/a/:c".into();
                out.path_params = vec![Field::new("c", ["1", "2"][self.roll(2) as usize])];
            }
            1 => (out.url, out.path_params) = ("{{baseUrl}}/z".into(), vec![]),
            2 => out.path_params = vec![Field::new("b", "{{mine}}")],
            _ => {}
        }
        (out.params, out.headers) = (self.rows(&doc.params), self.rows(&doc.headers));
        if self.roll(2) == 0 {
            let old = serde_json::from_str(&doc.body.text).unwrap_or(Value::Null);
            out.body.text = serde_json::to_string(&self.turned(&old, 0)).unwrap();
        }
        out
    }
}

fn tree(doc: &RequestDoc) -> Tree {
    let mut record = CollectionDoc::default();
    CollectionSpec {
        hash: "1".into(),
        ..CollectionSpec::default()
    }
    .put(&mut record.extra);
    let request = Tree {
        id: "one".into(),
        doc: Arc::new(Doc::Request(Box::new(doc.clone()))),
        children: vec![],
    };
    Tree {
        id: "all".into(),
        doc: Arc::new(Doc::Collection(record)),
        children: vec![request],
    }
}

fn stamped(doc: &RequestDoc) -> RequestDoc {
    let mut doc = doc.clone();
    doc.extra.clear();
    stamp(&mut doc, "GET /a".into(), "a");
    doc
}

fn bare(doc: &RequestDoc) -> RequestDoc {
    let mut doc = doc.clone();
    doc.extra.clear();
    doc
}

fn after(before: &RequestDoc, done: &Comparison) -> RequestDoc {
    done.updates
        .first()
        .map_or_else(|| before.clone(), |one| one.1.clone())
}

fn same(one: &RequestDoc, other: &RequestDoc) -> bool {
    let read = |doc: &RequestDoc| serde_json::from_str::<Value>(&doc.body.text).ok();
    let blank = |doc: &RequestDoc| {
        let mut doc = bare(doc);
        doc.body.text.clear();
        doc
    };
    read(one) == read(other) && blank(one) == blank(other)
}

#[test]
fn any_update_loses_nothing_and_settles() {
    let mut failures = vec![];
    for seed in 1..=ROUNDS {
        let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut first = RequestDoc {
            method: "GET".into(),
            ..RequestDoc::default()
        };
        (first.name, first.url) = ("name".into(), "{{baseUrl}}/a/:b".into());
        first.body.kind = BodyKind::Json;
        first.body.text = serde_json::to_string(&dice.json(0)).unwrap();
        first.params = vec![Field::new("p", "1"), Field::new("q", "2")];
        first.path_params = vec![Field::new("b", "1")];
        first.headers = vec![Field::new("h", "1")];
        let base = stamped(&first);
        let next = stamped(&dice.turn(&first));
        let mut mine = dice.turn(&base);
        mine.extra = base.extra.clone();
        let mut fail = |what: &str, found: &Comparison, got: &RequestDoc| {
            let parts: Vec<_> = found
                .changes
                .iter()
                .map(|one| (one.n, one.kind, &one.parts))
                .collect();
            failures.push(format!(
                "{seed} {what}\nbase {}\nnext {}\nmine {}\ngot {}\n{parts:?}",
                base.body.text, next.body.text, mine.body.text, got.body.text
            ));
        };

        // The document did not change: nothing to say, whatever the user did.
        let done = compare(&tree(&mine), &tree(&base), &Choices::default());
        if !done.changes.is_empty() || !done.updates.is_empty() {
            fail("unchanged document", &done, &mine);
        }
        // Nothing edited: exactly a new import, without a question.
        let listed = compare(&tree(&base), &tree(&next), &Choices::default());
        let done = everything_of(&base, &next, |_| None);
        if listed
            .changes
            .iter()
            .any(|one| one.kind == ChangeKind::Decision)
        {
            fail("asked about what nobody edited", &listed, &base);
        }
        if !same(&after(&base, &done), &next) {
            fail("not what a new import gives", &listed, &after(&base, &done));
        }
        // Nothing chosen: nothing written.
        let listed = compare(&tree(&mine), &tree(&next), &Choices::default());
        if !listed.updates.is_empty() {
            fail("wrote without a choice", &listed, &mine);
        }
        // Kept everywhere: the request stays as it was in every place asked about, and it settles.
        let kept = everything_of(&mine, &next, |_| Some(false));
        let settled = after(&mine, &kept);
        let again = compare(&tree(&settled), &tree(&next), &Choices::default());
        if !again.changes.is_empty() {
            fail("kept but asked again", &again, &settled);
        }
        let taken = after(&mine, &everything_of(&mine, &next, |n| Some(n % 2 == 0)));
        let again = compare(&tree(&taken), &tree(&next), &Choices::default());
        if !again.changes.is_empty() {
            fail("settled but asked again", &again, &taken);
        }
        // Only the update refused, or only one question answered: the rest is still offered.
        let only: Vec<u32> = listed.changes.iter().map(|one| one.n).collect();
        for n in only {
            let choices = Choices {
                take: BTreeSet::from([n]),
                ..Choices::default()
            };
            let one = after(&mine, &compare(&tree(&mine), &tree(&next), &choices));
            let left = compare(&tree(&one), &tree(&next), &Choices::default());
            let parts = |found: &Comparison| -> BTreeSet<String> {
                let all = found.changes.iter().flat_map(|one| &one.parts);
                all.map(|part| part.key.clone()).collect()
            };
            let took: BTreeSet<String> = listed
                .changes
                .iter()
                .filter(|one| one.n == n)
                .flat_map(|one| &one.parts)
                .map(|part| part.key.clone())
                .collect();
            let expected: BTreeSet<String> = parts(&listed).difference(&took).cloned().collect();
            // The variables of a path follow its address, which is another change here.
            if took
                .iter()
                .any(|key| key == "url" || key.starts_with("pathParams/"))
            {
                continue;
            }
            if one == mine {
                fail(&format!("nothing came of taking {n}"), &listed, &one);
            }
            if parts(&left) != expected {
                fail(
                    &format!(
                        "took {n} {took:?}: left {:?} not {expected:?}",
                        parts(&left)
                    ),
                    &listed,
                    &one,
                );
            }
        }
        // What the user wrote and the document never had stays.
        let settled = after(&mine, &everything_of(&mine, &next, |_| None));
        for (own, given, now) in [
            (&mine.headers, &base.headers, &settled.headers),
            (&mine.params, &base.params, &settled.params),
        ] {
            let was = |row: &Field| given.iter().find(|one| one.name == row.name);
            let is_own = |row: &Field| was(row).is_none_or(|one| one.value != row.value);
            let is_kept = |row: &Field| {
                now.iter()
                    .any(|one| one.name == row.name && one.value == row.value)
            };
            if own.iter().any(|row| is_own(row) && !is_kept(row)) {
                fail("lost a row", &listed, &settled);
            }
        }
        let object = |doc: &RequestDoc| match serde_json::from_str(&doc.body.text) {
            Ok(Value::Object(map)) => map,
            _ => Map::new(),
        };
        let (own, was, now) = (object(&mine), object(&base), object(&settled));
        let typed = own.iter().filter(|(name, value)| {
            !value.is_object() && !value.is_array() && was.get(*name) != Some(value)
        });
        for (name, value) in typed {
            if !was.is_empty() && now.get(name) != Some(value) {
                fail(&format!("lost {name}"), &listed, &settled);
            }
        }
        if RequestSpec::of(&settled.extra).is_none() {
            fail("lost the record", &listed, &settled);
        }
    }
    let count = failures.len();
    failures.sort_by_key(String::len);
    failures.truncate(5);
    assert!(count == 0, "{count} failures\n{}", failures.join("\n\n"));
}

/// Takes all that needs no decision, and settles each decision as `decide` says.
fn everything_of(
    mine: &RequestDoc,
    next: &RequestDoc,
    decide: impl Fn(u32) -> Option<bool>,
) -> Comparison {
    let listed = compare(&tree(mine), &tree(next), &Choices::default());
    let mut choices = Choices::default();
    for one in &listed.changes {
        let takes = match one.kind {
            ChangeKind::Decision => decide(one.n),
            _ => Some(true),
        };
        match takes {
            Some(true) => drop(choices.take.insert(one.n)),
            Some(false) => drop(choices.keep.insert(one.n)),
            None => {}
        }
    }
    compare(&tree(mine), &tree(next), &choices)
}
