//! A send step: SOAP, REST or HTTP, with its assertions.

use super::{
    Converter,
    steps::{Draft, groovy},
};
use crate::{
    legacy::script::Script,
    soapui::{
        assertions::Checks,
        expand::{Scope, expand},
        rest::find_method,
    },
    xml::Element,
};

impl<'a> Converter<'a> {
    pub(super) fn request_step(
        &mut self,
        step: &'a Element,
        config: &'a Element,
        kind: &str,
        scope: &Scope,
    ) -> Option<Draft> {
        let scope = &Scope {
            in_request: true,
            ..scope.clone()
        };
        self.expanded.computed.clear();
        let (call, mut doc) = match kind {
            "request" => {
                let call = config.child("request")?;
                let interface = config.child_text("interface");
                let operation = config.child_text("operation");
                let found = self.operation(interface.trim(), operation.trim());
                (call, self.soap(call, found, scope))
            }
            "restrequest" => {
                let call = config.child("restRequest")?;
                let interface = self.find_interface(config.value("service"));
                let path = config.value("resourcePath");
                let method = config.value("methodName");
                let found = interface.and_then(|one| find_method(one, path, method));
                let (verb, declared) = match found {
                    Some((method, declared)) => (method.value("method"), declared),
                    None => {
                        self.note_here("the resource of this step was not found, check the method");
                        ("GET", vec![])
                    }
                };
                (
                    call,
                    self.rest(call, interface, verb, path, declared, scope),
                )
            }
            _ => {
                let method = config.value("method");
                (config, self.rest(config, None, method, "", vec![], scope))
            }
        };
        let name = step.value("name");
        name.clone_into(&mut doc.name);
        doc.description = step.child_text("description").trim().to_owned();
        let mut after = Script::default();
        let (names, found) = (&self.names, &mut self.expanded);
        let mut change = |text: &str| expand(text, scope, names, found);
        let mut checks = Checks {
            script: &mut after,
            expand: &mut change,
            notes: vec![],
            kept: vec![],
        };
        for assertion in call.children_named("assertion") {
            checks.add(assertion);
        }
        let Checks { notes, kept, .. } = checks;
        for note in notes {
            self.note_here(note);
        }
        let kept = kept
            .iter()
            .map(|(title, code)| groovy(&mut self.variables, title, code))
            .collect();
        // The WS-Security script runs first; a transfer setting a variable is appended after it.
        let mut before = Script::default();
        for (variable, script) in self.expanded.computed.drain(..) {
            let variable = serde_json::Value::String(variable);
            before.line(format!("pm.variables.set({variable}, {script});"));
        }
        let prepared = std::mem::take(&mut doc.scripts.before_request);
        if !prepared.is_empty() {
            before.line(prepared);
        }
        Some(Draft {
            step: name.to_owned(),
            doc,
            before,
            after,
            kept,
        })
    }
}
