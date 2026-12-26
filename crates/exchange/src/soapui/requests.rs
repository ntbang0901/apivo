//! Một lời gọi của SoapUI thành request: phần chung và SOAP.

use s1post_store::{BodyDoc, BodyKind, Field, RequestDoc};

use super::{auth, convert::Converter, expand::Scope};
use crate::{
    legacy::secrets,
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
        self.add_password_header(call, &mut doc);
        secrets::hide_body(&mut self.variables, &mut doc);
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
        let endpoint = self.expand(&endpoint, scope);
        let joined = match path {
            "" => endpoint,
            path => format!(
                "{}/{}",
                endpoint.trim_end_matches('/'),
                path.trim_start_matches('/')
            ),
        };
        let found = self.addresses.of(&joined, self.from);
        let mut doc = RequestDoc {
            url: found.url,
            params: found.params,
            ..RequestDoc::default()
        };
        for (name, value) in headers_of(call) {
            let value = self.expand(&value, scope);
            let value = secrets::hide_header(&mut self.variables, &name, &value);
            doc.headers.push(Field::new(name, value));
        }
        if let Some(credentials) = call.child("credentials") {
            let (project, names, found) = (self.project.root, &self.names, &mut self.expanded);
            let mut expand = |text: &str| super::expand::expand(text, scope, names, found);
            doc.auth = auth::credentials(credentials, project, &mut expand, &mut self.variables);
        }
        if call.children_named("attachment").next().is_some() {
            self.note_here("có file đính kèm (attachment) chưa chuyển được");
        }
        doc
    }

    /// SoapUI tự thêm `wsse:UsernameToken` vào phong bì lúc gửi khi đặt "WSS-Password Type".
    fn add_password_header(&mut self, call: &Element, doc: &mut RequestDoc) {
        let kind = setting(call, "@wss-password-type");
        if kind.is_empty() {
            return;
        }
        if kind != "PasswordText" {
            self.note_here(
                "WS-Security dạng PasswordDigest chưa chuyển được, hãy viết vào phong bì",
            );
            return;
        }
        let Some(auth) = doc.auth.take() else {
            return;
        };
        let value = |name: &str| {
            let value = auth.params.get(name).and_then(|value| value.as_str());
            quick_xml::escape::escape(value.unwrap_or_default()).into_owned()
        };
        let header = format!(
            "<wsse:Security xmlns:wsse=\"http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-secext-1.0.xsd\">\
             <wsse:UsernameToken><wsse:Username>{}</wsse:Username><wsse:Password>{}</wsse:Password>\
             </wsse:UsernameToken></wsse:Security>",
            value("username"),
            value("password"),
        );
        match insert_header(&doc.body.text, &header) {
            Some(text) => doc.body.text = text,
            None => doc.auth = Some(auth),
        }
    }
}

/// Giá trị của một mục trong `<settings>`, trống khi không đặt.
fn setting(call: &Element, id: &str) -> String {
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

/// Chèn `content` vào đầu `Header` của phong bì SOAP.
fn insert_header(envelope: &str, content: &str) -> Option<String> {
    let document = xml::parse(envelope.as_bytes()).ok()?;
    let header = document.root.child("Header");
    match header {
        Some(header) => Some(set_content(
            envelope,
            header,
            &format!("{content}\n"),
            false,
        )),
        None => {
            let body = document.root.child("Body")?;
            let prefix = body.tag.strip_suffix("Body")?;
            let mut out = envelope.to_owned();
            out.insert_str(
                body.at,
                &format!("<{prefix}Header>{content}</{prefix}Header>\n"),
            );
            Some(out)
        }
    }
}

/// Đặt nội dung của một phần tử trong chữ XML. `replace` là thay hết, không thì chèn vào đầu.
pub fn set_content(text: &str, element: &Element, content: &str, replace: bool) -> String {
    let mut out = text.to_owned();
    match element.inside {
        Some((start, end)) => {
            let end = if replace { end } else { start };
            out.replace_range(start..end, content);
        }
        // Thẻ tự đóng được mở ra.
        None => {
            let tag = &element.tag;
            let closing = element.tag_end - "/>".len()..element.tag_end;
            out.replace_range(closing, &format!(">{content}</{tag}>"));
        }
    }
    out
}
