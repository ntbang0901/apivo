//! A piece of a content model: element, group, choice, with its occurrence limits.

use super::{DEEPEST, DEEPEST_BLOCKS, MOST_COPIES, MOST_ELEMENTS, Sampler};
use crate::xsd::{Def, owned};

impl<'a> Sampler<'_, 'a> {
    pub(super) fn particle(&mut self, def: Def<'a>) {
        if self.count >= MOST_ELEMENTS || self.blocks >= DEEPEST_BLOCKS {
            return;
        }
        self.blocks += 1;
        self.block(def);
        self.blocks -= 1;
    }

    fn block(&mut self, def: Def<'a>) {
        let Def { node, unit } = def;
        let (least, most) = occurs(def);
        if most == 0 || (least == 0 && !self.fill_optional) {
            return;
        }
        match node.name.as_str() {
            "element" => self.child_element(def, least, most),
            "sequence" | "all" => {
                self.occurrence(least, most);
                for child in node.elements() {
                    self.particle(Def { node: child, unit });
                }
            }
            "choice" => self.choice(def, least, most),
            "group" => {
                let name = owned(node.resolve(node.value("ref")));
                if let Some(group) = self.schemas.group(&name)
                    && self.depth <= DEEPEST
                {
                    self.occurrence(least, most);
                    // A group may refer to itself, so count it as an indentation level when recursing.
                    self.count += 1;
                    for child in group.node.elements() {
                        self.particle(Def {
                            node: child,
                            unit: group.unit,
                        });
                    }
                }
            }
            "any" => self.comment("Any element"),
            _ => {}
        }
    }

    fn occurrence(&mut self, least: u32, most: u32) {
        if least == 0 {
            self.comment("Optional");
        }
        match most {
            0 | 1 => {}
            u32::MAX => self.comment("Repeatable"),
            most => self.comment(&format!("At most {most} times")),
        }
    }

    fn child_element(&mut self, def: Def<'a>, least: u32, most: u32) {
        let Def { node, unit } = def;
        let reference = node.value("ref");
        let (space, found) = if reference.is_empty() {
            let is_qualified = match node.value("form") {
                "" => unit.qualified_elements,
                form => form == "qualified",
            };
            let space = if is_qualified { unit.namespace } else { "" };
            (space.to_owned(), Some(def))
        } else {
            let name = owned(node.resolve(reference));
            match self.schemas.element(&name) {
                Some(found) if found.node.value("abstract") == "true" => {
                    let substitute = self.schemas.substitute(&name);
                    let space =
                        substitute.map_or_else(String::new, |one| one.unit.namespace.into());
                    (space, substitute.or(Some(found)))
                }
                Some(found) => (found.unit.namespace.to_owned(), Some(found)),
                None => (name.0, None),
            }
        };
        let name = match found {
            Some(found) => found.node.value("name").to_owned(),
            None => owned(node.resolve(reference)).1,
        };
        let tag = self.prefixes.qualified(&space, &name);
        self.occurrence(least, most);
        for _ in 0..least.clamp(1, MOST_COPIES) {
            match found {
                Some(found) => self.declared(&tag, found),
                None => self.line(&format!("<{tag}/>")),
            }
        }
    }

    fn choice(&mut self, def: Def<'a>, least: u32, most: u32) {
        let Def { node, unit } = def;
        let names: Vec<&str> = node
            .children_named("element")
            .map(|one| match one.value("name") {
                "" => one.value("ref").rsplit(':').next().unwrap_or_default(),
                name => name,
            })
            .collect();
        self.occurrence(least, most);
        if names.len() > 1 {
            self.comment(&format!("Choose one of: {}", names.join(", ")));
        }
        // The first choice that writes something is used.
        for child in node.elements() {
            let before = self.out.len();
            let child = Def { node: child, unit };
            self.particle(child);
            if self.out.len() != before {
                break;
            }
        }
    }
}

fn occurs(def: Def) -> (u32, u32) {
    let number = |key: &str| match def.node.value(key) {
        "unbounded" => Some(u32::MAX),
        text => text.trim().parse().ok(),
    };
    let least = number("minOccurs").unwrap_or(1);
    let most = number("maxOccurs").unwrap_or(1).max(least);
    (
        least,
        if def.node.value("maxOccurs") == "0" {
            0
        } else {
            most
        },
    )
}
