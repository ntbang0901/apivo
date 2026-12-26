//! Dịch vụ REST tả bằng WADL.

mod build;
mod request;
#[cfg(test)]
mod tests;

use s1post_exchange::{Beside, Bundle, Chosen, Format, OptionSpec, Source, Unreadable, xml};

use crate::{
    format::toggle,
    xsd::{self, WADL},
};

pub struct Wadl;

const OPTIONS: &[OptionSpec] = &[toggle("optionalParams", false), toggle("examples", true)];

impl Format for Wadl {
    fn id(&self) -> &'static str {
        "wadl"
    }

    fn name(&self) -> &'static str {
        "WADL"
    }

    fn options(&self) -> &'static [OptionSpec] {
        OPTIONS
    }

    fn recognizes(&self, source: &Source) -> bool {
        xml::root(source.bytes)
            .is_some_and(|(namespace, name)| name == "application" && namespace.contains(WADL))
    }

    fn read(
        &self,
        source: &Source,
        options: &Chosen,
        beside: &dyn Beside,
    ) -> Result<Bundle, Unreadable> {
        let sources = xsd::load(source.bytes, beside)?;
        let settings = build::Settings {
            optional: options.toggle("optionalParams"),
            examples: options.toggle("examples"),
        };
        let mut bundle = build::build(&sources, settings, beside.address(), source.name)?;
        for reason in &sources.missing {
            bundle.note("", reason.clone());
        }
        Ok(bundle)
    }
}
