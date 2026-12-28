//! Encodes and reads `application/x-www-form-urlencoded`.

use url::form_urlencoded;

pub(crate) type Pairs = Vec<(String, String)>;

pub(crate) fn encode(pairs: &Pairs) -> String {
    let mut form = form_urlencoded::Serializer::new(String::new());
    form.extend_pairs(pairs);
    form.finish()
}

pub(crate) fn encode_text(text: &str) -> String {
    form_urlencoded::byte_serialize(text.as_bytes()).collect()
}

pub(crate) fn decode(text: &str) -> Pairs {
    form_urlencoded::parse(text.as_bytes())
        .into_owned()
        .collect()
}

/// Parameters added by the user win over same-named ones the app was going to send.
pub(crate) fn put(pairs: &mut Pairs, extra: &Pairs) {
    pairs.retain(|(name, _)| !extra.iter().any(|(own, _)| own == name));
    pairs.extend(extra.iter().cloned());
}
