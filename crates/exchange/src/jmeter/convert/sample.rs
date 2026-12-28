//! One HTTP Request with the pre-processors, extractors and assertions applied to it.

use std::sync::Arc;

use s1post_store::{Doc, Scripts, Tree};

use super::{Converter, Scope};
use crate::{
    jmeter::{
        checks::Checks,
        plan::{Node, prop},
        sampler::Inherited,
    },
    legacy::script::Script,
};

impl<'a> Converter<'a> {
    pub(super) fn sample<'t>(
        &mut self,
        node: &'t Node<'t>,
        outer: &Scope<'t>,
        id: String,
        name: &str,
    ) -> Tree {
        let mut scope = outer.clone();
        for child in &node.children {
            if child.is_on() {
                self.configure(child, &mut scope, &id);
            } else {
                self.disabled += 1;
            }
        }
        self.found.setup.clear();
        let inherited = Inherited {
            defaults: &scope.defaults,
            headers: &scope.headers,
            logins: &scope.logins,
        };
        let mut doc = self.request(node.element, &inherited);
        doc.name = name.to_owned();
        doc.description = prop(node.element, "TestPlan.comments").trim().to_owned();
        let (mut before, mut after) = (Script::default(), Script::default());
        for line in std::mem::take(&mut self.found.setup) {
            before.line(line);
        }
        // JMeter treats status 400 and up as failed, unless an assertion says to ignore the status.
        let ignores_status = scope
            .assertions
            .iter()
            .any(|one| prop(one.element, "Assertion.assume_success") == "true");
        if !ignores_status {
            after.test(
                "Request succeeded",
                "pm.expect(pm.response.code).to.be.below(400);",
            );
        }
        let mut checks = Checks {
            before: &mut before,
            after: &mut after,
            found: &mut self.found,
            variables: &mut self.variables,
            notes: vec![],
            kept: vec![],
        };
        for one in &scope.before {
            match one.kind() {
                "JSR223PreProcessor" | "BeanShellPreProcessor" => checks.code(one, false),
                kind => checks
                    .notes
                    .push(format!("pre-processor {kind} could not be converted")),
            }
        }
        for one in &scope.extractors {
            checks.extractor(one);
        }
        for one in &scope.assertions {
            checks.assertion(one);
        }
        let Checks { notes, kept, .. } = checks;
        for note in notes {
            self.note_here(note);
        }
        for block in kept {
            doc.description = format!("{}\n\n{block}", doc.description).trim().to_owned();
        }
        // Variables that `__…` functions in assertions need.
        for line in std::mem::take(&mut self.found.setup) {
            before.line(line);
        }
        doc.scripts = Scripts {
            before_request: before.finish(),
            after_response: after.finish(),
        };
        Tree {
            id,
            doc: Arc::new(Doc::Request(Box::new(doc))),
            children: vec![],
        }
    }
}
