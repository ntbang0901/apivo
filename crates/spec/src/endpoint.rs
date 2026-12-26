//! Địa chỉ dịch vụ ghi trong WSDL và WADL: máy chủ thành biến, để đổi môi trường chỉ phải đổi biến.

use s1post_exchange::Bundle;
use s1post_store::{Field, VariableDoc};
use url::Url;

#[derive(Default)]
pub struct Addresses {
    pub variables: Vec<VariableDoc>,
    known: Vec<(String, String)>,
}

/// Một địa chỉ đã tách thành phần URL và các tham số sau dấu `?`.
pub struct Endpoint {
    pub url: String,
    pub params: Vec<Field>,
}

impl Addresses {
    fn variable(&mut self, value: &str) -> String {
        if let Some((_, name)) = self.known.iter().find(|(known, _)| known == value) {
            return name.clone();
        }
        let name = match self.known.len() {
            0 => "baseUrl".to_owned(),
            count => format!("baseUrl{}", count + 1),
        };
        self.variables.push(VariableDoc::new(&name, value));
        self.known.push((value.to_owned(), name.clone()));
        name
    }

    /// `from` là địa chỉ mà tài liệu được tải về, để hiểu địa chỉ tương đối. `place` là chỗ nói tới
    /// trong lời chú.
    pub fn of(
        &mut self,
        address: &str,
        from: Option<&str>,
        bundle: &mut Bundle,
        place: &str,
    ) -> Endpoint {
        let base = from.and_then(|from| Url::parse(from).ok());
        let parsed = match Url::parse(address) {
            Ok(url) => Some(url),
            Err(_) => base.as_ref().and_then(|base| base.join(address).ok()),
        };
        let parsed =
            parsed.filter(|url| matches!(url.scheme(), "http" | "https") && !address.is_empty());
        let Some(url) = parsed else {
            let name = self.variable(address);
            return Endpoint {
                url: format!("{{{{{name}}}}}"),
                params: vec![],
            };
        };
        let origin = url.origin().ascii_serialization();
        if let Some(base) = &base
            && base.origin() != url.origin()
        {
            bundle.note(
                place,
                format!(
                    "Địa chỉ dịch vụ ghi trong file là {origin}, khác máy chủ đã tải file. Gửi không \
                     được thì đổi biến của địa chỉ này"
                ),
            );
        }
        let name = self.variable(&origin);
        let params = url
            .query()
            .into_iter()
            .flat_map(|query| query.split('&'))
            .filter(|pair| !pair.is_empty())
            .map(|pair| match pair.split_once('=') {
                Some((key, value)) => Field::new(key, value),
                None => Field {
                    name: pair.to_owned(),
                    ..Field::default()
                },
            })
            .collect();
        Endpoint {
            url: format!("{{{{{name}}}}}{}", url.path().trim_end_matches('/')),
            params,
        }
    }
}
