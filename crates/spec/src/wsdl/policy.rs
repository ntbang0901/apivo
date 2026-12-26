//! WS-Security và WS-Addressing mà WSDL khai bằng WS-Policy: viết sẵn vào phong bì của request.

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

/// Đòi hỏi của WS-Policy áp lên một port.
#[derive(Clone, Copy, Default)]
pub struct Policy {
    token: bool,
    digest: bool,
    timestamp: bool,
    /// Đòi ký hoặc mã hóa phong bì, việc app không làm được.
    certificate: bool,
    addressing: bool,
}

/// Các policy đã đặt tên, để theo `wsp:PolicyReference`.
pub struct Policies<'a> {
    by_id: HashMap<&'a str, &'a Element>,
    /// Có chỗ nào chỉ policy bằng tên không. Không thì không biết policy nào của binding nào, nên
    /// xét cả file.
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

    /// Đòi hỏi tính trên cả file.
    pub fn whole(&self) -> Policy {
        self.whole
    }

    /// `scopes` là port, binding, portType và service của một port.
    pub fn of(&self, scopes: &[&'a Element]) -> Policy {
        if !self.named {
            return self.whole;
        }
        // Service chứa mọi port, nên chỉ lấy những gì nằm thẳng trong nó.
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

/// `wsu:Id` hay `xml:id` của một policy.
fn id_of(element: &Element) -> Option<&str> {
    element
        .attributes()
        .find(|(name, _)| name.ends_with(":Id") || name.ends_with(":id"))
        .map(|(_, value)| value)
}

/// Tên những policy mà phần tử này chỉ tới, bằng `PolicyReference` hay `wsp:PolicyURIs`.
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

    /// Thiếu chữ ký thì thẻ UsernameToken một mình không qua được, nên để người dùng viết cả.
    fn signs_in(&self) -> bool {
        self.token && !self.certificate
    }

    /// Biến phải điền khi một trong các port đòi đăng nhập.
    pub fn variables(ports: &[Policy]) -> Vec<VariableDoc> {
        if !ports.iter().any(Policy::signs_in) {
            return vec![];
        }
        let mut password = VariableDoc::new(PASSWORD, "");
        password.secret = true;
        vec![VariableDoc::new(USERNAME, ""), password]
    }

    /// Các dòng thêm vào `Header` và đoạn script chạy trước mỗi lần gửi.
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
                "Đã viết sẵn thẻ WS-Security UsernameToken vào Header, điền biến username và \
                 password của collection trước khi gửi",
            );
        }
        if ports.iter().any(|one| one.certificate) {
            bundle.note(
                "",
                "Dịch vụ đòi WS-Security bằng chứng chỉ hoặc SAML. App chưa ký được phong bì, hãy \
                 viết thẻ wsse:Security vào <soapenv:Header> của request",
            );
        }
        if ports.iter().any(|one| one.addressing) {
            bundle.note(
                "",
                "Đã viết sẵn các thẻ wsa:Action, wsa:To, wsa:MessageID theo WS-Addressing mà dịch \
                 vụ khai",
            );
        }
    }
}

/// Không khai Action thì theo SOAPAction, không có nữa thì theo quy tắc đặt mặc định của W3C.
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
