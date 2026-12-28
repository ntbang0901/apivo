use std::collections::{HashMap, HashSet};

use s1post_exchange::Note;
use s1post_store::Tree;

use super::Builder;
use crate::files::Issue;

/// A note repeated in more places than this is merged into one.
const MOST_SAME: usize = 3;
const MOST: usize = 200;

/// Notes gathered while building, keyed by ID because the request's folder is not known yet.
#[derive(Default)]
pub(super) struct Notes {
    all: Vec<(String, String)>,
    /// The note, then the places that said it.
    said: HashMap<String, HashSet<String>>,
}

impl Notes {
    /// An empty `id` means the whole collection.
    pub fn add(&mut self, id: &str, text: impl Into<String>) {
        let text = text.into();
        // What was already said about the whole collection is not repeated on each request.
        let places = self.said.entry(text.clone()).or_default();
        if !places.contains("") && places.insert(id.to_owned()) {
            self.all.push((id.to_owned(), text));
        }
    }

    /// Returns the notes worth listing, and how many were dropped for being too many.
    pub fn finish(&mut self, collection: &Tree) -> (Vec<Note>, usize) {
        let mut places = HashMap::new();
        for child in &collection.children {
            name_places(child, "", &mut places);
        }
        let mut same: HashMap<&str, usize> = HashMap::new();
        for (_, text) in &self.all {
            *same.entry(text).or_default() += 1;
        }
        let mut notes = vec![];
        for (id, text) in &self.all {
            let count = same.get(text.as_str()).copied().unwrap_or(0);
            let place = places.get(id.as_str()).cloned().unwrap_or_default();
            if count <= MOST_SAME {
                notes.push(Note {
                    place,
                    text: text.clone(),
                });
            } else if count != usize::MAX {
                same.insert(text, usize::MAX);
                notes.push(Note {
                    place,
                    text: match count - 1 {
                        1 => format!("{text}. Also applies to 1 other place"),
                        others => format!("{text}. Also applies to {others} other places"),
                    },
                });
            }
        }
        let unlisted = notes.len().saturating_sub(MOST);
        notes.truncate(MOST);
        (notes, unlisted)
    }
}

fn name_places<'t>(tree: &'t Tree, inside: &str, places: &mut HashMap<&'t str, String>) {
    let place = match inside {
        "" => tree.doc.name().to_owned(),
        inside => format!("{inside} / {}", tree.doc.name()),
    };
    for child in &tree.children {
        name_places(child, &place, places);
    }
    places.insert(&tree.id, place);
}

impl Builder<'_, '_> {
    pub(super) fn issue(&mut self, id: &str, issue: &Issue) {
        let place = self.schemas.refs.files.describe(issue.at);
        self.notes
            .add(id, format!("{} ({place})", capital(&issue.text)));
    }
}

fn capital(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters).collect()
}
