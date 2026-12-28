//! The data generator step (DataGen): common scripts become variables recomputed each time a later request is sent.

use super::{
    Converter,
    steps::{Case, Draft},
};
use crate::{
    legacy::{script::Script, variables::clean},
    soapui::groovy,
    xml::Element,
};

/// Variable name of `${step#property}`.
fn variable(step: &str, property: &str) -> String {
    clean(&format!("{step}_{property}"))
}

/// Properties of a step: (name, type, JavaScript expression when convertible).
fn properties(step: &Element) -> impl Iterator<Item = (String, &str, Option<String>)> {
    let config = step.child("config");
    config
        .into_iter()
        .flat_map(|config| config.children_named("property"))
        .filter_map(|property| {
            let inside = property.child("configuration");
            let name = property.child_text("name");
            let kind = property.value("type");
            let script = inside.filter(|_| kind == "Script");
            let value = script.and_then(|one| groovy::step::value(&one.child_text("script")));
            (!name.is_empty()).then_some((name, kind, value))
        })
}

/// The result of a Groovy step that only produces a value: (variable, JavaScript).
fn result(step: &Element) -> Option<(String, String)> {
    let code = step.child("config")?.child_text("script");
    let value = groovy::step::value(&code)?;
    Some((variable(step.value("name"), "result"), value))
}

/// Variable names of every value the app can compute in these steps.
pub(super) fn generated(steps: &[&Element]) -> Vec<String> {
    let mut found = vec![];
    for step in steps.iter().filter(|step| step.value("disabled") != "true") {
        match step.value("type") {
            "datagen" => {
                let name = step.value("name");
                let computed = properties(step).filter(|(.., value)| value.is_some());
                found.extend(computed.map(|(property, ..)| variable(name, &property)));
            }
            "groovy" => found.extend(result(step).map(|(name, _)| name)),
            _ => {}
        }
    }
    found
}

impl Case<'_> {
    /// Add a request. Pending values are set before any other code of it.
    pub(super) fn add(&mut self, mut draft: Draft) {
        if !self.pending.is_empty() {
            let mut before = Script::default();
            for (variable, value) in self.pending.drain(..) {
                before.set(&variable, &value);
            }
            let prepared = std::mem::take(&mut draft.before).finish();
            if !prepared.is_empty() {
                before.line(prepared);
            }
            draft.before = before;
        }
        self.drafts.push(draft);
    }
}

impl Converter<'_> {
    /// `false` when the Groovy step does more than produce one value.
    pub(super) fn generate_result(&mut self, step: &Element, case: &mut Case) -> bool {
        let found = result(step);
        let is_computed = found.is_some();
        case.pending.extend(found);
        is_computed
    }

    pub(super) fn generate(&mut self, step: &Element, case: &mut Case) {
        let name = step.value("name");
        for (property, kind, value) in properties(step) {
            let variable = variable(name, &property);
            match value {
                Some(value) => case.pending.push((variable, value)),
                None => self.note_here(format!(
                    "the app cannot generate property \"{property}\" (type {kind}) yet: fill in variable {{{{{variable}}}}}"
                )),
            }
        }
    }
}
