//! System variables `{{#…}}` into dynamic variables with the same meaning.

use crate::foreign;

pub(super) fn variables_in(text: &str) -> String {
    foreign::rewrite(text, "{{", "}}", &mut |inside| {
        let inside = inside.trim();
        let (name, argument) = inside
            .split_once(',')
            .map_or((inside, ""), |(name, rest)| (name.trim(), rest.trim()));
        let found = match (name, argument) {
            ("#guid", "") => "$guid".to_owned(),
            ("#number", "") => "$randomInt".to_owned(),
            ("#email", "") => "$randomEmail".to_owned(),
            ("#bool", "") => "$randomBoolean".to_owned(),
            ("#name", "") => "$randomFullName".to_owned(),
            // `#date` defaults to milliseconds.
            ("#date", "") => "$isoTimestamp | date('x')".to_owned(),
            ("#date", "'X'" | "\"X\"") => "$timestamp".to_owned(),
            ("#date", format) => format!("$isoTimestamp | date('{}')", pattern(format)?),
            ("#dateISO", "") => "$isoTimestamp".to_owned(),
            _ => return None,
        };
        Some(format!("{{{{{found}}}}}"))
    })
}

/// The quoted date pattern, without the `{year: 1}` offset.
fn pattern(argument: &str) -> Option<String> {
    let inside = argument
        .strip_prefix('\'')
        .and_then(|rest| rest.strip_suffix('\''))
        .or_else(|| argument.strip_prefix('"')?.strip_suffix('"'))?;
    (!inside.contains(['\'', '"', '{'])).then(|| inside.replace("fff", "SSS"))
}
