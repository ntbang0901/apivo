//! WS-Security và WS-Addressing mà WSDL khai bằng WS-Policy: viết sẵn vào phong bì của request.

use s1post_exchange::{
    Bundle,
    soap::{Addressing, Security, UsernameToken},
};
use s1post_store::VariableDoc;

use super::model::Operation;
use crate::xsd::{Name, Sources};

/// Chính sách gắn theo từng binding, nhưng ở đây xét cả file: một dịch vụ hiếm khi khai hai kiểu.
pub struct Policy {
    token: bool,
    digest: bool,
    timestamp: bool,
    /// Đòi ký hoặc mã hóa phong bì, việc app không làm được.
    certificate: bool,
    addressing: bool,
}

impl Policy {
    pub fn read(sources: &Sources) -> Self {
        let asks = |wanted: &str| {
            sources.files.iter().any(|file| {
                let all = file.document.root.descendants();
                all.iter().any(|element| element.name == wanted)
            })
        };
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

    pub fn variables(&self) -> Vec<VariableDoc> {
        if !self.signs_in() {
            return vec![];
        }
        let mut password = VariableDoc::new("password", "");
        password.secret = true;
        vec![VariableDoc::new("username", ""), password]
    }

    /// Các dòng thêm vào `Header` và đoạn script chạy trước mỗi lần gửi.
    pub fn header(&self, operation: &Operation, interface: &Name, to: &str) -> (String, String) {
        let mut lines = vec![];
        let mut script = String::new();
        if self.signs_in() {
            let security = Security {
                user: Some(UsernameToken {
                    username: "{{username}}".into(),
                    password: "{{password}}".into(),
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

    pub fn notes(&self, bundle: &mut Bundle) {
        if self.signs_in() {
            bundle.note(
                "",
                "Đã viết sẵn thẻ WS-Security UsernameToken vào Header, điền biến username và \
                 password của collection trước khi gửi",
            );
        }
        if self.certificate {
            bundle.note(
                "",
                "Dịch vụ đòi WS-Security bằng chứng chỉ hoặc SAML. App chưa ký được phong bì, hãy \
                 viết thẻ wsse:Security vào <soapenv:Header> của request",
            );
        }
        if self.addressing {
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
