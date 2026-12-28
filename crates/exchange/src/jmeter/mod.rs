//! JMeter `.jmx` test plans.

mod checks;
mod convert;
mod functions;
mod jsr;
mod load;
mod plan;
mod sampler;
#[cfg(test)]
mod scope_tests;
#[cfg(test)]
mod send_tests;
#[cfg(test)]
mod tests;

pub use load::{LoadPlan, ThreadGroupKind, load_plans};

use crate::{Beside, Bundle, Chosen, Format, Source, Unreadable, xml};

pub struct JMeter;

impl Format for JMeter {
    fn id(&self) -> &'static str {
        "jmeter"
    }

    fn name(&self) -> &'static str {
        "JMeter"
    }

    fn recognizes(&self, source: &Source) -> bool {
        xml::root(source.bytes).is_some_and(|(_, name)| name == "jmeterTestPlan")
    }

    fn read(&self, source: &Source, _: &Chosen, beside: &dyn Beside) -> Result<Bundle, Unreadable> {
        let document = xml::parse(source.bytes)?;
        let plan = plan::tree(&document.root)?;
        let bundle = convert::convert(&plan, beside);
        if bundle
            .collections
            .iter()
            .all(|tree| tree.children.is_empty())
        {
            // Notes about loops or conditions are not why there are no requests.
            let reason = bundle.notes.iter().find(|note| {
                !note.place.is_empty()
                    && note.text.contains("be converted")
                    && !note.text.contains("in the folder")
            });
            return Err(Unreadable::new(match reason {
                Some(note) => format!(
                    "this test plan has no HTTP Request. {}: {}",
                    note.place, note.text
                ),
                None => "this test plan has no HTTP Request".into(),
            }));
        }
        Ok(bundle)
    }
}
