//! Một lời gọi của SoapUI thành request: phần chung và SOAP.

use s1post_store::{BodyDoc, BodyKind, Field, RequestDoc};

use super::{auth, convert::Converter, expand::Scope};
use crate::{
    legacy::{address, secrets},
    xml::{self, Element},
};

pub struct Operation<'a> {
    pub interface: &'a Element,
    pub action: &'a str,
}

impl<'a> Converter<'a> {
    pub fn find_interface(&self, name: &str) -> Option<&'a Element> {
        let found = self.project.interfaces.iter();
        found.copied().find(|one| one.value("name") == name)
    }

    pub fn operation(&self, interface: &str, operation: &str) -> Option<Operation<'a>> {
        let interface = self.find_interface(interface)?;
        let found = interface
            .children_named("operation")
            .find(|one| one.value("name") == operation)?;
        Some(Operation {
            interface,
            action: found.value("action"),
        })
    }

    /// `call` là thẻ `<request>` của một operation SOAP.
    pub fn soap(
        &mut self,
        call: &'a Element,
        operation: Option<Operation<'a>>,
        scope: &Scope,
    ) -> RequestDoc {
        let interface = operation.as_ref().map(|one| one.interface);
        let mut doc = self.start(call, interface, scope, "");
        doc.method = "POST".into();
        let action = operation.map_or("", |one| one.action);
        let is_new = interface.is_some_and(|one| one.value("soapVersion") == "1_2");
        let mut content_type = if is_new {
            "application/soap+xml; charset=utf-8".to_owned()
        } else {
            "text/xml; charset=utf-8".to_owned()
        };
        if is_new && !action.is_empty() {
            content_type += &format!("; action=\"{action}\"");
        }
        let mut headers = vec![Field::new("Content-Type", content_type)];
        if !is_new {
            headers.push(Field::new("SOAPAction", format!("\"{action}\"")));
        }
        // Header người dùng viết thêm thắng header app tự dựng.
        for field in std::mem::take(&mut doc.headers) {
            let same = headers
                .iter_mut()
                .find(|one| one.name.eq_ignore_ascii_case(&field.name));
            match same {
                Some(same) => same.value = field.value,
                None => headers.push(field),
            }
        }
        doc.headers = headers;
        let text = self.expand(&call.child_text("request"), scope);
        doc.body = BodyDoc {
            kind: BodyKind::Xml,
            text: text.trim().replace("\r\n", "\n").replace('\r', "\n"),
            ..BodyDoc::default()
        };
        secrets::hide_body(&mut self.variables, &mut doc);
        self.add_security(call, &mut doc, scope);
        self.add_addressing(call, action, &mut doc, scope);
        doc
    }

    /// Phần giống nhau của mọi lời gọi: địa chỉ, header, xác thực.
    pub(super) fn start(
        &mut self,
        call: &'a Element,
        interface: Option<&'a Element>,
        scope: &Scope,
        path: &str,
    ) -> RequestDoc {
        let mut endpoint = call.child_text("endpoint").trim().to_owned();
        if endpoint.is_empty()
            && let Some(first) = interface
                .and_then(|one| one.child("endpoints"))
                .and_then(|list| list.child("endpoint"))
        {
            endpoint = first.text().trim().to_owned();
        }
        let mut endpoint = self.expand(&endpoint, scope);
        let service = interface.and_then(|one| self.services.get(one.value("name")));
        if let Some(service) = service {
            endpoint = service.address(endpoint);
        }
        let joined = match path {
            "" => endpoint,
            path => format!(
                "{}/{}",
                endpoint.trim_end_matches('/'),
                path.trim_start_matches('/')
            ),
        };
        let (joined, login) = address::take_login(joined, &mut self.variables);
        let found = self.addresses.of(&joined, self.from);
        let mut doc = RequestDoc {
            url: found.url,
            params: found.params,
            auth: login,
            ..RequestDoc::default()
        };
        secrets::hide_params(&mut self.variables, &mut doc.params);
        for (name, value) in headers_of(call) {
            let value = self.expand(&value, scope);
            let value = secrets::hide_header(&mut self.variables, &name, &value);
            doc.headers.push(Field::new(name, value));
        }
        if let Some(credentials) = call.child("credentials") {
            let (project, names, found) = (self.project.root, &self.names, &mut self.expanded);
            let mut expand = |text: &str| super::expand::expand(text, scope, names, found);
            doc.auth = auth::credentials(credentials, project, &mut expand, &mut self.variables)
                .or(doc.auth);
        }
        if call.children_named("attachment").next().is_some() {
            self.note_here("có file đính kèm (attachment) chưa chuyển được");
        }
        doc
    }
}

/// Giá trị của một mục trong `<settings>`, trống khi không đặt.
pub(super) fn setting(call: &Element, id: &str) -> String {
    call.child("settings")
        .into_iter()
        .flat_map(Element::elements)
        .find(|one| one.value("id").ends_with(id))
        .map(|one| one.text().trim().to_owned())
        .unwrap_or_default()
}

/// Header viết thêm được cất thành một đoạn XML nằm trong chuỗi.
fn headers_of(call: &Element) -> Vec<(String, String)> {
    let text = setting(call, "@request-headers");
    if text.is_empty() {
        return vec![];
    }
    let Ok(document) = xml::parse(format!("<headers>{text}</headers>").as_bytes()) else {
        return vec![];
    };
    document
        .root
        .descendants()
        .into_iter()
        .filter(|one| one.name == "entry")
        .map(|one| (one.value("key").to_owned(), one.value("value").to_owned()))
        .filter(|(name, _)| !name.is_empty())
        .collect()
}
