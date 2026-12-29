//! Valid sample values for simple types.

use s1post_exchange::xml::Element;

use super::{Schemas, XSD, owned};
use crate::schema::pattern::Pattern;

/// Inheritance chains of simple types are short; longer means types referring to each other.
const DEEPEST: usize = 16;
const LONGEST: usize = 200;

/// Limits gathered along the inheritance chain. The one declared nearest the user wins.
#[derive(Default)]
struct Facets<'a> {
    first_choice: Option<&'a str>,
    pattern: Option<&'a str>,
    length: Option<usize>,
    min_length: Option<usize>,
    max_length: Option<usize>,
    min: Option<i128>,
    max: Option<i128>,
    fraction_digits: Option<usize>,
}

impl<'a> Facets<'a> {
    fn read(&mut self, restriction: &'a Element) {
        for facet in restriction.elements() {
            let value = facet.value("value");
            let number = || value.trim().parse::<i128>().ok();
            let size = || value.trim().parse::<usize>().ok();
            let keep = |slot: &mut Option<i128>, found: Option<i128>| *slot = slot.or(found);
            match facet.name.as_str() {
                "enumeration" => self.first_choice = self.first_choice.or(Some(value)),
                "pattern" => self.pattern = self.pattern.or(Some(value)),
                "length" => self.length = self.length.or(size()),
                "minLength" => self.min_length = self.min_length.or(size()),
                "maxLength" => self.max_length = self.max_length.or(size()),
                "minInclusive" => keep(&mut self.min, number()),
                "maxInclusive" => keep(&mut self.max, number()),
                "minExclusive" => keep(&mut self.min, number().map(|one| one.saturating_add(1))),
                "maxExclusive" => keep(&mut self.max, number().map(|one| one.saturating_sub(1))),
                "fractionDigits" => self.fraction_digits = self.fraction_digits.or(size()),
                _ => {}
            }
        }
    }
}

impl Schemas<'_> {
    /// A sample value of a named simple type.
    pub(crate) fn named_value(&self, space: &str, name: &str) -> String {
        self.named_within(space, name, DEEPEST)
    }

    fn named_within(&self, space: &str, name: &str, left: usize) -> String {
        if space == XSD {
            return builtin(name, &Facets::default());
        }
        match self.type_of(&(space.to_owned(), name.to_owned())) {
            Some(def) => self.value_within(def.node, left),
            None => builtin(name, &Facets::default()),
        }
    }

    /// `simple` is a `<simpleType>` element, or anything containing a `restriction`.
    pub(super) fn value_of(&self, simple: &Element) -> String {
        self.value_within(simple, DEEPEST)
    }

    /// `left` steps remain for the whole chain: a list or union can lead back to its own type.
    fn value_within(&self, simple: &Element, left: usize) -> String {
        let mut facets = Facets::default();
        let mut node = simple;
        for left in (0..left).rev() {
            if let Some(list) = node.child("list") {
                return match list.value("itemType") {
                    "" => list
                        .child("simpleType")
                        .map_or_else(String::new, |one| self.value_within(one, left)),
                    item => {
                        let (space, name) = owned(list.resolve(item));
                        self.named_within(&space, &name, left)
                    }
                };
            }
            if let Some(union) = node.child("union") {
                let member = union.value("memberTypes").split_whitespace().next();
                return match member {
                    Some(member) => {
                        let (space, name) = owned(union.resolve(member));
                        self.named_within(&space, &name, left)
                    }
                    None => union
                        .child("simpleType")
                        .map_or_else(String::new, |one| self.value_within(one, left)),
                };
            }
            let Some(restriction) = node.child("restriction") else {
                break;
            };
            facets.read(restriction);
            let base = restriction.value("base");
            if base.is_empty() {
                match restriction.child("simpleType") {
                    Some(inner) => node = inner,
                    None => break,
                }
                continue;
            }
            let name = owned(restriction.resolve(base));
            match self.type_of(&name).filter(|_| name.0 != XSD) {
                Some(def) => node = def.node,
                None => return builtin(&name.1, &facets),
            }
        }
        builtin("string", &facets)
    }
}

fn builtin(name: &str, facets: &Facets) -> String {
    if let Some(choice) = facets.first_choice {
        return choice.to_owned();
    }
    let number = |wanted: i128| {
        let low = facets.min.unwrap_or(i128::MIN);
        let high = facets.max.unwrap_or(i128::MAX);
        wanted.max(low).min(high.max(low))
    };
    let fixed = |sample: &str| sample.to_owned();
    match name {
        "boolean" => fixed("true"),
        "int" | "integer" | "long" | "short" | "byte" | "unsignedInt" | "unsignedLong"
        | "unsignedShort" | "unsignedByte" | "nonNegativeInteger" | "positiveInteger" => {
            number(1).to_string()
        }
        "negativeInteger" => number(-1).to_string(),
        "nonPositiveInteger" => number(0).to_string(),
        "decimal" | "float" | "double" => match facets.fraction_digits {
            Some(0) => number(1).to_string(),
            _ if facets.min.is_some() || facets.max.is_some() => number(1).to_string(),
            _ => fixed("1.5"),
        },
        "date" => fixed("2026-01-01"),
        "dateTime" | "dateTimeStamp" => fixed("2026-01-01T09:30:00Z"),
        "time" => fixed("09:30:00"),
        "gYear" => fixed("2026"),
        "gYearMonth" => fixed("2026-01"),
        "gMonth" => fixed("--01"),
        "gDay" => fixed("---01"),
        "gMonthDay" => fixed("--01-01"),
        "duration" | "dayTimeDuration" => fixed("P1D"),
        "yearMonthDuration" => fixed("P1M"),
        "base64Binary" => fixed("c3RyaW5n"),
        "hexBinary" => fixed("0FA1"),
        "anyURI" => fixed("https://example.com"),
        "language" => fixed("vi"),
        "ID" | "IDREF" | "IDREFS" | "NCName" | "Name" | "ENTITY" | "ENTITIES" => fixed("id1"),
        "NMTOKEN" | "NMTOKENS" => fixed("a1"),
        "QName" | "NOTATION" => fixed("xsd:string"),
        _ => text(facets),
    }
}

/// Text according to `pattern` and length limits.
fn text(facets: &Facets) -> String {
    let least = facets
        .length
        .or(facets.min_length)
        .unwrap_or(0)
        .min(LONGEST);
    let most = facets.length.or(facets.max_length).unwrap_or(LONGEST);
    if let Some(found) = facets
        .pattern
        .and_then(Pattern::parse)
        .and_then(|pattern| pattern.example(least, most.max(least), 0))
    {
        return found;
    }
    let mut value = "string".to_owned();
    while value.len() < least {
        value.push_str("string");
    }
    value.truncate(most.min(value.len()).max(least.min(value.len())));
    if facets.length.is_some() {
        value.truncate(least);
    }
    value
}
