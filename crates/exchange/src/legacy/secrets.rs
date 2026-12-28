//! Passwords and tokens written directly in headers, bodies and scripts of old files.

use s1post_store::Field;

use super::variables::Variables;

mod body;
mod literals;
mod sweep;

pub use body::hide_body;
pub use literals::{hide_quoted, hide_script};
pub use sweep::sweep;

/// Auth headers: keep the scheme (`Bearer`, `Basic`), hide only the secret part.
pub fn hide_header(variables: &mut Variables, name: &str, value: &str) -> String {
    if value.contains("{{") {
        return value.to_owned();
    }
    let is_credential = ["authorization", "proxy-authorization"]
        .iter()
        .any(|one| name.eq_ignore_ascii_case(one));
    if is_credential {
        let (scheme, secret) = value.split_once(' ').unwrap_or(("", value));
        if secret.trim().is_empty() {
            return value.to_owned();
        }
        let variable = match scheme.to_ascii_lowercase().as_str() {
            "basic" => "basic_auth",
            _ => "token",
        };
        let variable = variables.secret(variable, secret.trim());
        return format!("{scheme} {{{{{variable}}}}}")
            .trim_start()
            .to_owned();
    }
    // Cookies carry the sign-in session.
    if name.eq_ignore_ascii_case("cookie") {
        let variable = variables.secret("cookie", value);
        return format!("{{{{{variable}}}}}");
    }
    variables.hide(name, value)
}

/// Params written in the address or declared on the request.
pub fn hide_params(variables: &mut Variables, params: &mut [Field]) {
    for field in params {
        let value = field.value.take();
        field.value = value.map(|value| variables.hide(&field.name, &value));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use s1post_store::{Doc, RequestDoc, Tree};

    use super::*;

    /// Test suites often write the field name where the value goes (`<token>accessToken</token>`). Replacing that text
    /// everywhere would break scripts, paths and JSON keys.
    #[test]
    fn a_placeholder_word_does_not_rewrite_names_elsewhere() {
        let mut variables = Variables::default();
        variables.add("accessToken", "");
        variables.secret("token", "accessToken");
        variables.secret("password", "MậtKhẩu");
        variables.secret("key", "k-91-xyz");
        let script = "pm.variables.set(\"accessToken\", pm.response.json()?.accessToken);\n\
                      const at = json.MậtKhẩu; const a = { \"MậtKhẩu\": 1, MậtKhẩuCũ: 'MậtKhẩu' };\n\
                      send('k-91-xyz', 'xk-91-xyzx');";
        let mut tree = Tree {
            id: "a".into(),
            doc: Arc::new(Doc::Request(Box::new(RequestDoc {
                url: "http://a.test/MậtKhẩu/x?MậtKhẩu=1&p=MậtKhẩu".into(),
                scripts: s1post_store::Scripts {
                    before_request: script.into(),
                    ..Default::default()
                },
                ..RequestDoc::default()
            }))),
            children: vec![],
        };
        sweep(&mut tree, &mut [], &variables);
        let Doc::Request(doc) = tree.doc.as_ref() else {
            panic!("expected a request");
        };
        assert_eq!(
            doc.scripts.before_request,
            "pm.variables.set(\"accessToken\", pm.response.json()?.accessToken);\n\
             const at = json.MậtKhẩu; const a = { \"MậtKhẩu\": 1, MậtKhẩuCũ: pm.variables.replaceIn('{{password}}') };\n\
             send(pm.variables.replaceIn('{{key}}'), pm.variables.replaceIn('x{{key}}x'));"
        );
        assert_eq!(doc.url, "http://a.test/MậtKhẩu/x?MậtKhẩu=1&p={{password}}");
    }

    #[test]
    fn credentials_in_headers_keep_their_scheme() {
        let mut variables = Variables::default();
        let value = hide_header(&mut variables, "Authorization", "Bearer abc.def");
        assert_eq!(value, "Bearer {{token}}");
        let value = hide_header(&mut variables, "authorization", "Basic YW46MQ==");
        assert_eq!(value, "Basic {{basic_auth}}");
        assert_eq!(
            hide_header(&mut variables, "Accept", "text/xml"),
            "text/xml"
        );
        assert_eq!(
            hide_header(&mut variables, "X-Api-Key", "k1"),
            "{{X-Api-Key}}"
        );
    }
}
