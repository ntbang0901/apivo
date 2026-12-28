//! WS-Security and WS-Addressing declared by the WSDL through WS-Policy: written into the request envelope.

use std::collections::{HashMap, HashSet};

use s1post_exchange::{
    Bundle,
    soap::{Addressing, Security, UsernameToken},
    xml::Element,
};
use s1post_store::VariableDoc;

use super::model::Operation;
use crate::xsd::{Name, Sources};

const USERNAME: &str = "username";
const PASSWORD: &str = "password";

/// What WS-Policy demands of a port.
#[derive(Clone, Copy, Default)]
pub struct Policy {
    token: bool,
    digest: bool,
    timestamp: bool,
    /// Requires signing or encrypting the envelope, which the app cannot do.
    certificate: bool,
    addressing: bool,
}

/// Named policies, to follow `wsp:PolicyReference`.
pub struct Policies<'a> {
    by_id: HashMap<&'a str, &'a Element>,
    /// Whether anything refers to a policy by name. If not, which policy belongs to which binding is unknown, so
    /// the whole file is considered.
    named: bool,
    whole: Policy,
}

impl<'a> Policies<'a> {
    pub fn read(sources: &'a Sources) -> Self {
        let all: Vec<&Element> = sources
            .files
            .iter()
            .flat_map(|file| file.document.root.descendants())
            .collect();
        let by_id = all
            .iter()
            .filter(|one| one.name == "Policy")
            .filter_map(|one| Some((id_of(one)?, *one)))
            .collect();
        Self {
            by_id,
            named: all.iter().any(|one| !references(one).is_empty()),
            whole: Policy::of(&all),
        }
    }

    /// Demands computed over the whole file.
    pub fn whole(&self) -> Policy {
        self.whole
    }

    /// `scopes` are the port, binding, portType and service of one port.
    pub fn of(&self, scopes: &[&'a Element]) -> Policy {
        if !self.named {
            return self.whole;
        }
        // A service holds every port, so only take what sits directly in it.
        let mut waiting: Vec<&Element> = scopes
            .iter()
            .flat_map(|one| match one.name.as_str() {
                "service" => one
                    .elements()
                    .filter(|child| !matches!(child.name.as_str(), "port" | "endpoint"))
                    .chain([*one])
                    .collect::<Vec<_>>(),
                _ => std::iter::once(*one).chain(one.descendants()).collect(),
            })
            .collect();
        let mut found = vec![];
        let mut seen = HashSet::new();
        while let Some(element) = waiting.pop() {
            found.push(element);
            for id in references(element) {
                if seen.insert(id)
                    && let Some(policy) = self.by_id.get(id)
                {
                    waiting.push(policy);
                    waiting.extend(policy.descendants());
                }
            }
        }
        Policy::of(&found)
    }
}

/// `wsu:Id` or `xml:id` of a policy.
fn id_of(element: &Element) -> Option<&str> {
    element
        .attributes()
        .find(|(name, _)| name.ends_with(":Id") || name.ends_with(":id"))
        .map(|(_, value)| value)
}

/// Names of the policies this element refers to, through `PolicyReference` or `wsp:PolicyURIs`.
fn references(element: &Element) -> Vec<&str> {
    let direct = (element.name == "PolicyReference").then(|| element.value("URI"));
    let listed = element
        .attributes()
        .filter(|(name, _)| name.ends_with("PolicyURIs"))
        .flat_map(|(_, value)| value.split_whitespace());
    direct
        .into_iter()
        .chain(listed)
        .filter_map(|uri| uri.strip_prefix('#'))
        .collect()
}

impl Policy {
    fn of(elements: &[&Element]) -> Self {
        let asks = |wanted: &str| elements.iter().any(|one| one.name == wanted);
        Self {
            token: asks("UsernameToken"),
            digest: asks("HashPassword"),
            timestamp: asks("IncludeTimestamp"),
            certificate: asks("X509Token") || asks("SamlToken"),
            addressing: asks("UsingAddressing") || asks("Addressing"),
        }
    }

    /// Without a signature a UsernameToken alone does not pass, so let the user write both.
    fn signs_in(&self) -> bool {
        self.token && !self.certificate
    }

    /// Variables to fill when one of the ports requires sign-in.
    pub fn variables(ports: &[Policy]) -> Vec<VariableDoc> {
        if !ports.iter().any(Policy::signs_in) {
            return vec![];
        }
        let mut password = VariableDoc::new(PASSWORD, "");
        password.secret = true;
        vec![VariableDoc::new(USERNAME, ""), password]
    }

    /// Lines added to `Header` and the script that runs before each send.
    pub fn header(&self, operation: &Operation, interface: &Name, to: &str) -> (String, String) {
        let mut lines = vec![];
        let mut script = String::new();
        if self.signs_in() {
            let [username, password] = [USERNAME, PASSWORD].map(|name| format!("{{{{{name}}}}}"));
            let security = Security {
                user: Some(UsernameToken {
                    username,
                    password,
                    digest: self.digest,
                }),
                timestamp: self.timestamp.then_some(300),
            };
            let (element, before) = security.build();
            lines.push(element);
            script = before;
        }
        if self.addressing {
            let addressing = Addressing {
                action: action(operation, interface),
                to: to.to_owned(),
                message_id: "urn:uuid:{{$guid}}".into(),
                ..Addressing::default()
            };
            lines.push(addressing.build().replace("><wsa:", ">\n    <wsa:"));
        }
        let header = lines.iter().map(|line| format!("    {line}\n")).collect();
        (header, script)
    }

    pub fn notes(ports: &[Policy], bundle: &mut Bundle) {
        if ports.iter().any(Policy::signs_in) {
            bundle.note(
                "",
                "A WS-Security UsernameToken element is already in the Header, fill in the username and \
                password variables of the collection before sending",
            );
        }
        if ports.iter().any(|one| one.certificate) {
            bundle.note(
                "",
                "The service requires WS-Security with a certificate or SAML. The app cannot sign the envelope, \
                write the wsse:Security element into the <soapenv:Header> of the request",
            );
        }
        if ports.iter().any(|one| one.addressing) {
            bundle.note(
                "",
                "The wsa:Action, wsa:To and wsa:MessageID elements are already written, following the WS-Addressing the \
                service declares",
            );
        }
    }
}

/// Without a declared Action use SOAPAction, and failing that the W3C default rule.
fn action(operation: &Operation, interface: &Name) -> String {
    let declared = [&operation.addressing_action, &operation.action];
    if let Some(found) = declared.into_iter().find(|one| !one.is_empty()) {
        return found.clone();
    }
    let (namespace, port_type) = (interface.0.trim_end_matches('/'), &interface.1);
    let between = if namespace.starts_with("urn:") {
        ':'
    } else {
        '/'
    };
    let input = match operation.output {
        Some(_) => "Request",
        None => "",
    };
    format!(
        "{namespace}{between}{port_type}{between}{}{input}",
        operation.name
    )
}
