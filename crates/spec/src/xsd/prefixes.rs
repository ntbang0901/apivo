//! Namespace prefixes of sample XML.

use quick_xml::escape::escape;

use super::{SOAP_ENCODING, XSD, XSI};

/// Prefix of every namespace used, to declare once on the outermost tag.
#[derive(Default)]
pub struct Prefixes {
    used: Vec<(String, String)>,
    wanted: Vec<(String, String)>,
}

impl Prefixes {
    /// The prefix wanted for a namespace, usually the one the WSDL uses.
    pub fn prefer(&mut self, namespace: &str, prefix: &str) {
        let is_reserved =
            ["soapenv", "soapenc", "xsi", "xsd", "xml", "xmlns", ""].contains(&prefix);
        if !is_reserved && !namespace.is_empty() {
            self.wanted.push((namespace.to_owned(), prefix.to_owned()));
        }
    }

    pub fn of(&mut self, namespace: &str) -> String {
        match namespace {
            "" => return String::new(),
            XSI => return self.keep(XSI, "xsi"),
            XSD => return self.keep(XSD, "xsd"),
            SOAP_ENCODING => return self.keep(SOAP_ENCODING, "soapenc"),
            _ => {}
        }
        if let Some((_, prefix)) = self.used.iter().find(|(known, _)| known == namespace) {
            return prefix.clone();
        }
        let wanted = self.wanted.iter().find(|(known, _)| known == namespace);
        let is_free = |prefix: &String| self.used.iter().all(|(_, used)| used != prefix);
        let prefix = wanted
            .map(|(_, prefix)| prefix.clone())
            .filter(is_free)
            .or_else(|| (1..).map(|number| format!("ns{number}")).find(is_free))
            .unwrap_or_default();
        self.keep(namespace, &prefix)
    }

    fn keep(&mut self, namespace: &str, prefix: &str) -> String {
        if self.used.iter().all(|(known, _)| known != namespace) {
            self.used.push((namespace.to_owned(), prefix.to_owned()));
        }
        prefix.to_owned()
    }

    /// The `xmlns:…` attributes, in order of first use.
    pub fn declarations(&self) -> String {
        let one =
            |(space, prefix): &(String, String)| format!(" xmlns:{prefix}=\"{}\"", escape(space));
        self.used.iter().map(one).collect()
    }

    pub fn qualified(&mut self, namespace: &str, name: &str) -> String {
        match self.of(namespace).as_str() {
            "" => name.to_owned(),
            prefix => format!("{prefix}:{name}"),
        }
    }
}
