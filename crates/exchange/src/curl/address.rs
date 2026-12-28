use percent_encoding::percent_decode_str;
use s1post_model::UrlDef;
use s1post_store::Field;

use crate::Unreadable;

/// An address split into the parts of a request.
pub(super) struct Address {
    pub url: String,
    pub params: Vec<Field>,
    pub path_params: Vec<Field>,
    pub host: String,
    /// Name and password written in the address itself.
    pub login: Option<(String, String)>,
}

/// `query` is what other flags add after the `?`.
pub(super) fn read(text: &str, query: &str) -> Result<Address, Unreadable> {
    let text = text.trim();
    let mut def = UrlDef::parse(&with_query(text, query));
    let scheme = def.protocol.as_deref().unwrap_or("http").to_lowercase();
    if !["http", "https"].contains(&scheme.as_str()) && !scheme.contains("{{") {
        return Err(Unreadable::new(format!(
            "the address uses {scheme}://, the app can only send http and https"
        )));
    }
    let login = def.auth.take().map(|auth| {
        let (user, password) = auth.split_once(':').unwrap_or((&auth, ""));
        (decoded(user), decoded(password))
    });
    let params = std::mem::take(&mut def.query);
    Ok(Address {
        params: params
            .into_iter()
            .map(|param| Field {
                value: param.value,
                ..Field::new(param.key, "")
            })
            .collect(),
        path_params: def
            .variables
            .iter()
            .map(|variable| Field::new(&variable.key, ""))
            .collect(),
        host: def.host.clone().unwrap_or_default(),
        url: def.text(),
        login,
    })
}

fn decoded(text: &str) -> String {
    percent_decode_str(text).decode_utf8_lossy().into_owned()
}

fn with_query(url: &str, query: &str) -> String {
    if query.is_empty() {
        return url.to_owned();
    }
    let (front, hash) = url.split_at(url.find('#').unwrap_or(url.len()));
    let mark = match front.split_once('?') {
        None => "?",
        Some((_, "")) => "",
        Some(_) => "&",
    };
    format!("{front}{mark}{query}{hash}")
}

/// This text may be an address even without `http://`.
pub(super) fn looks_like_address(text: &str) -> bool {
    text.contains(['.', ':', '/', '{', '$']) || text.eq_ignore_ascii_case("localhost")
}

/// curl reads `[1-3]` and `{a,b}` as several addresses, so to mean those characters you write `\[`.
/// Returns the address with those `\` removed, and whether the address is such a pattern.
pub(super) fn unglobbed(url: &str) -> (String, bool) {
    let mut text = String::new();
    let mut is_pattern = false;
    let mut rest = url.chars();
    while let Some(c) = rest.next() {
        let after = rest.as_str();
        match c {
            '\\' if after.starts_with(['[', ']', '{', '}']) => text.extend(rest.next()),
            '[' => {
                let inside = after.split(']').next().unwrap_or_default();
                is_pattern |= inside.contains('-') && !inside.contains("::");
                text.push(c);
            }
            '{' if !after.starts_with('{') && !text.ends_with('{') => {
                is_pattern |= after.split('}').next().unwrap_or_default().contains(',');
                text.push(c);
            }
            c => text.push(c),
        }
    }
    (text, is_pattern)
}
