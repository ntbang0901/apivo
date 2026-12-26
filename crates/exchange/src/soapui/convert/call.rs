//! Bước "Run TestCase": các request của test case được gọi nằm ngay tại chỗ gọi.

use super::{Converter, steps::Case};
use crate::{
    legacy::script::{Script, literal},
    soapui::expand::{Owner, Scope},
    xml::Element,
};

/// ReadyAPI cho gọi lồng nhau tùy ý, nhưng quá mức này thì số request nhân lên rất nhanh.
const DEEPEST: usize = 5;

impl<'a> Converter<'a> {
    /// Test case mà từng bước "Run TestCase" gọi: (tên bước, suite, thứ tự).
    pub(super) fn called(&self, steps: &[&Element]) -> Vec<(String, usize, usize)> {
        steps
            .iter()
            .filter(|step| step.value("type") == "calltestcase")
            .filter_map(|step| {
                let (suite, number, _) = self.find_case(step.child("config")?)?;
                Some((step.value("name").to_owned(), suite, number))
            })
            .collect()
    }

    fn find_case(&self, config: &Element) -> Option<(usize, usize, &'a Element)> {
        let target = config.child_text("targetTestCase");
        let target = target.trim();
        if target.is_empty() {
            return None;
        }
        let suites = self.project.suites.iter().enumerate();
        suites
            .flat_map(|(suite, one)| {
                let cases = one.cases.iter().enumerate();
                cases.map(move |(number, case)| (suite, number, *case))
            })
            .find(|(.., case)| case.value("id") == target)
    }

    pub(super) fn call(
        &mut self,
        step: &Element,
        config: &Element,
        scope: &Scope,
        case: &mut Case<'a>,
    ) {
        let Some((suite, number, node)) = self.find_case(config) else {
            return self.note_here("không tìm thấy test case mà bước này gọi");
        };
        if self.calls.contains(&(suite, number)) {
            return self.note_here("test case gọi lại chính nó, lần gọi này bị bỏ");
        }
        if self.calls.len() > DEEPEST {
            return self.note_here(format!("gọi lồng quá {DEEPEST} tầng, lần gọi này bị bỏ"));
        }
        let inputs = self.inputs(config, scope, &Owner::Case(suite, number));
        let call = step.value("name");
        let place = self.place.clone();
        let outer = std::mem::take(&mut self.expanded.from_responses);
        let mut called = Case {
            sources: std::mem::take(&mut case.sources),
            pending: std::mem::take(&mut case.pending),
            ..Case::default()
        };
        self.calls.push((suite, number));
        self.walk(node, suite, number, &place, &mut called);
        self.calls.pop();
        self.place = place;
        self.expanded.from_responses = outer;
        case.sources = called.sources;
        case.pending = called.pending;
        if let Some(first) = called.drafts.first_mut() {
            first.kept.splice(0..0, called.kept);
            let mut before = inputs;
            let prepared = std::mem::take(&mut first.before).finish();
            if !prepared.is_empty() {
                before.line(prepared);
            }
            first.before = before;
        }
        case.drafts
            .extend(called.drafts.into_iter().map(|mut draft| {
                draft.doc.name = format!("{call}: {}", draft.doc.name);
                draft.step = format!("{call}/{}", draft.step);
                draft
            }));
    }

    /// Giá trị truyền vào ghi đè property cùng tên của test case được gọi.
    fn inputs(&mut self, config: &Element, scope: &Scope, owner: &Owner) -> Script {
        let mut script = Script::default();
        let passed = config.child("properties");
        for one in passed
            .into_iter()
            .flat_map(|all| all.children_named("property"))
        {
            let (name, value) = (one.child_text("name"), one.child_text("value"));
            if name.is_empty() || value.is_empty() {
                continue;
            }
            let value = self.expand(&value, scope);
            let variable = self.names.of(owner, &name);
            let declared = self.variables.list.iter().find(|one| one.name == variable);
            let declared = declared.and_then(|one| one.value.as_ref()?.as_str());
            if declared == Some(value.as_str()) {
                continue;
            }
            let value = self.variables.hide(&name, &value);
            script.set(&variable, &literal(&value));
        }
        script
    }
}
