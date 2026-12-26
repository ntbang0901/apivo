//! Địa chỉ dịch vụ ghi trong file: máy chủ thành biến, để đổi môi trường chỉ phải đổi biến.

use s1post_store::{Field, VariableDoc};
use url::Url;

/// Các máy chủ đã gặp, mỗi cái một biến: `baseUrl`, `baseUrl2`…
#[derive(Default)]
pub struct Addresses {
    pub variables: Vec<VariableDoc>,
    known: Vec<(String, String)>,
}

/// Một địa chỉ đã tách thành phần URL và các tham số sau dấu `?`.
pub struct Endpoint {
    pub url: String,
    pub params: Vec<Field>,
    /// Máy chủ trong địa chỉ, khi địa chỉ là một địa chỉ web đọc được.
    pub origin: Option<String>,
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

    /// `from` là địa chỉ mà tài liệu được tải về, để hiểu địa chỉ tương đối. Địa chỉ đã bắt đầu bằng
    /// một biến thì giữ nguyên.
    pub fn of(&mut self, address: &str, from: Option<&str>) -> Endpoint {
        let (address, query) = match address.split_once('?') {
            Some((address, query)) => (address, query),
            None => (address, ""),
        };
        let params: Vec<Field> = query
            .split('&')
            .filter(|pair| !pair.is_empty())
            .map(|pair| match pair.split_once('=') {
                Some((key, value)) => Field::new(key, value),
                None => Field {
                    name: pair.to_owned(),
                    ..Field::default()
                },
            })
            .collect();
        if address.starts_with("{{") {
            return Endpoint {
                url: address.to_owned(),
                params,
                origin: None,
            };
        }
        let parsed = match Url::parse(address) {
            Ok(url) => Some(url),
            Err(_) => from
                .and_then(|from| Url::parse(from).ok())
                .and_then(|base| base.join(address).ok()),
        };
        let parsed =
            parsed.filter(|url| matches!(url.scheme(), "http" | "https") && !address.is_empty());
        let Some(url) = parsed else {
            let name = self.variable(address);
            return Endpoint {
                url: format!("{{{{{name}}}}}"),
                params,
                origin: None,
            };
        };
        let origin = url.origin().ascii_serialization();
        let name = self.variable(&origin);
        // Lấy đường dẫn đúng như đã viết, để `{{biến}}` trong đó không bị mã hóa.
        let path = match address.split_once("://") {
            Some((_, rest)) => rest.find('/').map_or("", |at| &rest[at..]),
            None => url.path(),
        };
        Endpoint {
            url: format!("{{{{{name}}}}}{}", path.trim_end_matches('/')),
            params,
            origin: Some(origin),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts_become_variables_and_paths_stay() {
        let mut addresses = Addresses::default();
        let one = addresses.of("http://a.test:81/x/y?k=1&d", None);
        assert_eq!(one.url, "{{baseUrl}}/x/y");
        assert_eq!(one.params.len(), 2);
        assert_eq!(addresses.of("https://b.test/", None).url, "{{baseUrl2}}");
        assert_eq!(
            addresses.of("http://a.test:81/{{v}}", None).url,
            "{{baseUrl}}/{{v}}"
        );
        assert_eq!(addresses.of("{{host}}/x", None).url, "{{host}}/x");
        assert_eq!(
            addresses.of("/rel", Some("http://c.test/w?wsdl")).url,
            "{{baseUrl3}}/rel"
        );
        assert_eq!(addresses.of("chưa biết", None).url, "{{baseUrl4}}");
        assert_eq!(addresses.variables[3].value, Some("chưa biết".into()));
    }
}
