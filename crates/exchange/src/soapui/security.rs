//! WS-Security and WS-Addressing that SoapUI adds to the envelope when sending, per the request's settings.

use s1post_store::RequestDoc;

use super::{
    convert::Converter,
    expand::{Scope, expand},
    requests::setting,
};
use crate::{
    soap::{Addressing, Security, UsernameToken, insert_header, script_variables},
    xml::Element,
};

impl<'a> Converter<'a> {
    /// Configured under the project's "Outgoing WSS", or the request's own "WSS-Password Type".
    pub(super) fn add_security(&mut self, call: &'a Element, doc: &mut RequestDoc, scope: &Scope) {
        let mut security = Security::default();
        let chosen = call.value("outgoingWss");
        if !chosen.is_empty() {
            self.outgoing(chosen, &mut security, scope);
        }
        let kind = match setting(call, "@wss-password-type") {
            kind if kind.is_empty() => call.value("wssPasswordType").to_owned(),
            kind => kind,
        };
        // This type takes the request's own name and password, so the request stops sending Basic.
        let mut taken = None;
        if !kind.is_empty()
            && security.user.is_none()
            && let Some(auth) = doc.auth.take()
        {
            let value = |name: &str| {
                let value = auth.params.get(name).and_then(|value| value.as_str());
                value.unwrap_or_default().to_owned()
            };
            security.user = Some(UsernameToken {
                username: value("username"),
                password: value("password"),
                digest: kind == "PasswordDigest",
            });
            taken = Some(auth);
        }
        let (header, script) = security.build();
        if header.is_empty() {
            return;
        }
        match insert_header(&doc.body.text, &header) {
            Some(text) => {
                doc.body.text = text;
                doc.scripts.before_request = script;
                for one in script_variables(&header) {
                    let value = one.value.as_ref().and_then(|value| value.as_str());
                    self.variables.add(&one.name, value.unwrap_or_default());
                }
            }
            None => {
                doc.auth = taken;
                self.note_here(
                    "WS-Security was not added because the body is not a readable SOAP envelope",
                );
            }
        }
    }

    fn outgoing(&mut self, chosen: &str, security: &mut Security, scope: &Scope) {
        let container = self.project.root.child("wssContainer");
        let found = container
            .into_iter()
            .flat_map(|one| one.children_named("outgoing"));
        let Some(outgoing) = found
            .into_iter()
            .find(|one| one.child_text("name").trim() == chosen)
        else {
            self.note_here(format!(
                "the request uses WS-Security configuration \"{chosen}\", which is not in the project"
            ));
            return;
        };
        for entry in outgoing.children_named("entry") {
            let configured = |name: &str| {
                let found = entry.child("configuration").and_then(|one| one.child(name));
                found.map_or_else(String::new, |one| one.text().trim().to_owned())
            };
            match entry.value("type") {
                "Timestamp" => {
                    security.timestamp = Some(configured("timeToLive").parse().unwrap_or(0));
                }
                "Username" => {
                    let username = self.expand(entry.value("username"), scope);
                    let mut password = self.expand(entry.value("password"), scope);
                    if !password.is_empty() && !password.contains("{{") {
                        password = format!("{{{{{}}}}}", self.variables.secret("password", &password));
                    }
                    security.user = Some(UsernameToken {
                        username,
                        password,
                        digest: configured("passwordType") == "PasswordDigest",
                    });
                }
                kind => self.note_here(format!(
                    "the {kind} part of WS-Security could not be converted; add it by hand if the server requires it"
                )),
            }
        }
    }

    pub(super) fn add_addressing(
        &mut self,
        call: &Element,
        action: &str,
        doc: &mut RequestDoc,
        scope: &Scope,
    ) {
        if call.value("useWsAddressing") != "true" {
            return;
        }
        let config = call.child("wsaConfig");
        let written = |name: &str| config.map_or("", |one| one.value(name));
        // An unset "default" box counts as on.
        let or_default = |name: &str, flag: &str, default: &str| match written(name) {
            "" if written(flag) != "false" => default.to_owned(),
            value => value.to_owned(),
        };
        let to = or_default("to", "addDefaultTo", &doc.url);
        let message_id = or_default("messageID", "generateMessageId", "urn:uuid:{{$guid}}");
        let action = or_default("action", "addDefaultAction", action);
        let (names, found) = (&self.names, &mut self.expanded);
        let mut change = |text: &str| expand(text, scope, names, found);
        let addressing = Addressing {
            is_old: written("version") == "200408",
            action: change(&action),
            to: change(&to),
            message_id,
            reply_to: change(written("replyTo")),
            fault_to: change(written("faultTo")),
        };
        match insert_header(&doc.body.text, &addressing.build()) {
            Some(text) => doc.body.text = text,
            None => self
                .note_here("WS-Addressing was not added because the body is not a SOAP envelope"),
        }
    }
}
