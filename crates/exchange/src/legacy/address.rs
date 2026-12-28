//! Service addresses written in a file: the server becomes a variable, so switching environments only changes it.

use percent_encoding::percent_decode_str;
use s1post_store::{AuthDoc, Field, VariableDoc};
use url::Url;

use super::{secrets::hide_params, variables::Variables};

/// The servers met, one variable each: `baseUrl`, `baseUrl2`…
#[derive(Default)]
pub struct Addresses {
    pub variables: Vec<VariableDoc>,
    known: Vec<(String, String)>,
}

/// An address split into the URL part and the params after `?`.
pub struct Endpoint {
    pub url: String,
    pub params: Vec<Field>,
    /// The server in the address, when it is a readable web address.
    pub origin: Option<String>,
    /// Credentials written in the address.
    pub login: Option<AuthDoc>,
}

/// Move `user:password@` out of the address into Basic auth, the password going into a secret variable.
pub fn take_login(address: String, variables: &mut Variables) -> (String, Option<AuthDoc>) {
    let Some((scheme, rest)) = address.split_once("://") else {
        return (address, None);
    };
    let (authority, path) = rest.split_at(rest.find(['/', '?']).unwrap_or(rest.len()));
    let Some((login, host)) = authority.rsplit_once('@') else {
        return (address, None);
    };
    let read = |text: &str| percent_decode_str(text).decode_utf8_lossy().into_owned();
    let (username, password) = login.split_once(':').unwrap_or((login, ""));
    let mut password = read(password);
    if !password.is_empty() && !password.contains("{{") {
        password = format!("{{{{{}}}}}", variables.secret("password", &password));
    }
    let params = [("username", read(username)), ("password", password)];
    let auth = AuthDoc {
        kind: "basic".into(),
        params: params
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value.into()))
            .collect(),
    };
    (format!("{scheme}://{host}{path}"), Some(auth))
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

    /// `from` is the address the document was downloaded from, to resolve relative addresses. An address that already starts with
    /// a variable is kept as is.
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
                login: None,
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
                login: None,
            };
        };
        let origin = url.origin().ascii_serialization();
        let name = self.variable(&origin);
        // Take the path exactly as written, so `{{variables}}` in it are not encoded.
        let path = match address.split_once("://") {
            Some((_, rest)) => rest.find('/').map_or("", |at| &rest[at..]),
            None => url.path(),
        };
        Endpoint {
            url: format!("{{{{{name}}}}}{}", path.trim_end_matches('/')),
            params,
            origin: Some(origin),
            login: None,
        }
    }

    /// Like `of`, but credentials and secret params written in the address move into `variables`.
    pub fn without_secrets(
        &mut self,
        address: &str,
        from: Option<&str>,
        variables: &mut Variables,
    ) -> Endpoint {
        let (address, login) = take_login(address.to_owned(), variables);
        let mut endpoint = self.of(&address, from);
        hide_params(variables, &mut endpoint.params);
        Endpoint { login, ..endpoint }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_login_leaves_the_address() {
        let mut variables = Variables::default();
        let mut take = |address: &str| take_login(address.to_owned(), &mut variables);
        let (address, auth) = take("http://an%40b:{{mk}}@{{host}}/x@y");
        assert_eq!(address, "http://{{host}}/x@y");
        let auth = auth.unwrap();
        assert_eq!(auth.params["username"], "an@b");
        assert_eq!(auth.params["password"], "{{mk}}");
        assert_eq!(
            take("http://a.test/x@y"),
            ("http://a.test/x@y".into(), None)
        );
    }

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
