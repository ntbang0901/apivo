//! Property Transfers into variable-setting scripts, or variable placeholders in the target request.

use super::{Converter, steps::Case};
use crate::{
    legacy::variables::clean,
    soapui::{
        expand::{Owner, Scope},
        transfer::{self, Transfer},
    },
};

impl Converter<'_> {
    pub(super) fn transfer(
        &mut self,
        one: &Transfer,
        position: usize,
        case: &mut Case,
        scope: &Scope,
    ) {
        let Some((suite, number)) = scope.case else {
            return;
        };
        let owner = |step: &str| {
            let called = || {
                let found = scope.calls.iter().find(|(name, ..)| name == step);
                found.map(|&(_, suite, number)| Owner::Case(suite, number))
            };
            let own = transfer::level(step, suite, number).or_else(|| {
                scope
                    .properties
                    .iter()
                    .any(|name| name == step)
                    .then(|| Owner::Step(suite, number, step.to_owned()))
            });
            own.or_else(called)
        };
        let failed = |why: &str| format!("property transfer \"{}\" {why}", one.title());
        let target = if one.target_type.eq_ignore_ascii_case("request") {
            let variable = clean(&format!("{}_{}", one.target_step, one.name)).replace(' ', "_");
            let Some(draft) = case
                .drafts
                .iter_mut()
                .find(|draft| draft.step == one.target_step)
            else {
                return self.note_here(failed("writes into a step that has no request"));
            };
            if !transfer::into_body(&mut draft.doc.body.text, &one.target_path, &variable) {
                let place = &one.target_path;
                return self.note_here(failed(&format!(
                    "\"{place}\" was not found in the body of {}: write {{{{{variable}}}}} there",
                    draft.step
                )));
            }
            variable
        } else if let Some(owner) = owner(&one.target_step) {
            self.names.of(&owner, &one.target_type)
        } else {
            // A property of a REST step is the request parameter of the same name.
            let variable =
                clean(&format!("{}_{}", one.target_step, one.target_type)).replace(' ', "_");
            let draft = case
                .drafts
                .iter_mut()
                .find(|draft| draft.step == one.target_step);
            let field = draft.and_then(|draft| {
                let doc = &mut draft.doc;
                let all = doc
                    .params
                    .iter_mut()
                    .chain(&mut doc.path_params)
                    .chain(&mut doc.headers);
                all.into_iter().find(|field| field.name == one.target_type)
            });
            let Some(field) = field else {
                return self.note_here(failed("writes to a place the app cannot set yet"));
            };
            field.value = Some(format!("{{{{{variable}}}}}"));
            field.enabled = true;
            variable
        };
        // A generated value is set right before the next request, so it can only be read from there on.
        let result = clean(&format!("{}_{}", one.source_step, one.source_type));
        if scope.generated.contains(&result)
            && let Some(draft) = case.drafts.get_mut(position)
        {
            let value = format!("pm.variables.get({})", serde_json::Value::String(result));
            return draft.before.set(&target, &value);
        }
        // Attach the script to the request the value comes from, or to the one right before the transfer.
        let is_response = ["response", "responseasxml"]
            .iter()
            .any(|kind| one.source_type.eq_ignore_ascii_case(kind));
        let (at, value) = if is_response {
            let Some(at) = case
                .drafts
                .iter()
                .position(|draft| draft.step == one.source_step)
            else {
                return self.note_here(failed("reads the response of a step that has no request"));
            };
            match transfer::from_response(&mut case.drafts[at].after, &one.source_path) {
                Some(value) => (at, value),
                None => {
                    return self.note_here(failed(&format!(
                        "uses path \"{}\", which could not be converted",
                        one.source_path
                    )));
                }
            }
        } else {
            // A data source column is available under its name when running with the data file.
            let source = if scope.sources.contains(&one.source_step) {
                clean(&one.source_type)
            } else if scope.computing.contains(&one.source_step) {
                // Same name as `${step#name}`, so filling it once covers both.
                let variable = clean(&format!("{}_{}", one.source_step, one.source_type));
                if !scope.generated.contains(&variable) {
                    self.note_here(failed(&format!(
                        "takes the result of step \"{}\", which the app cannot compute yet: fill in variable {{{{{variable}}}}}",
                        one.source_step
                    )));
                    self.expanded.unfilled.insert(variable.clone());
                }
                variable
            } else if let Some(from) = owner(&one.source_step) {
                self.names.of(&from, &one.source_type)
            } else {
                return self.note_here(failed("reads from a place the app cannot read yet"));
            };
            let value = format!("pm.variables.get({})", serde_json::Value::String(source));
            (position.saturating_sub(1), value)
        };
        match case.drafts.get_mut(at) {
            // With no request before it, assign right before the first request.
            Some(draft) if position == 0 => draft.before.set(&target, &value),
            Some(draft) => draft.after.set(&target, &value),
            None => self.note_here(failed("has no request to attach to")),
        }
    }
}
