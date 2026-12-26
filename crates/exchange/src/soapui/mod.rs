//! Project của SoapUI và ReadyAPI: một file XML, hoặc một thư mục (composite project).

mod assertions;
mod auth;
mod convert;
mod datasource;
mod environment;
mod expand;
mod groovy;
mod project;
mod requests;
mod rest;
mod security;
#[cfg(test)]
mod send_tests;
#[cfg(test)]
mod shape_tests;
#[cfg(test)]
mod tests;
mod transfer;

use crate::{Beside, Bundle, Chosen, Format, Source, Unreadable, xml};

pub struct SoapUi;

const NAMESPACE: &str = "eviware.com/soapui";

impl Format for SoapUi {
    fn id(&self) -> &'static str {
        "soapui"
    }

    fn name(&self) -> &'static str {
        "SoapUI"
    }

    fn recognizes(&self, source: &Source) -> bool {
        xml::root(source.bytes)
            .is_some_and(|(space, name)| name == "soapui-project" && space.contains(NAMESPACE))
    }

    fn read(&self, source: &Source, _: &Chosen, beside: &dyn Beside) -> Result<Bundle, Unreadable> {
        let files = project::load(source, beside)?;
        let project = files.project()?;
        Ok(convert::convert(&project, beside))
    }
}
