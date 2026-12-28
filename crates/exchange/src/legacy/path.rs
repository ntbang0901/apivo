//! SoapUI and WADL paths with `{name}` blanks into request path variables.

use s1post_store::{Field, RequestDoc};

/// Split off a blank at the start of `text`: its name and what follows. `{{variable}}` is not a blank.
fn slot(text: &str) -> Option<(&str, &str)> {
    let (name, after) = text.strip_prefix('{')?.split_once('}')?;
    (!name.is_empty() && !name.contains('{')).then_some((name, after))
}

/// Whether the path has a blank of this name.
pub fn has_slot(url: &str, name: &str) -> bool {
    let wanted = format!("{{{name}}}");
    url.match_indices(&wanted)
        .any(|(at, _)| !url[..at].ends_with('{'))
}

/// A blank filling a whole segment (or with only a suffix such as `.json`) becomes `:name`. One inside a segment, like
/// `{from}-{to}`, cannot be written as `:name`, so `inline` gets the name and value and returns the text to put
/// there. Values come from `doc.path_params`; params with no place in the path are dropped.
pub fn place_params(doc: &mut RequestDoc, mut inline: impl FnMut(&Field) -> String) {
    let declared = std::mem::take(&mut doc.path_params);
    let of = |name: &str| {
        let found = declared.iter().find(|one| one.name == name);
        found.cloned().unwrap_or_else(|| Field::new(name, ""))
    };
    let mut segments = vec![];
    for segment in doc.url.split('/') {
        if let Some((name, after)) = slot(segment)
            && !name.contains('.')
            && (after.is_empty() || (after.starts_with('.') && !after.contains('{')))
        {
            segments.push(format!(":{name}{after}"));
            if doc.path_params.iter().all(|one| one.name != name) {
                doc.path_params.push(of(name));
            }
            continue;
        }
        let mut text = String::new();
        let mut rest = segment;
        while let Some(at) = rest.find('{') {
            text.push_str(&rest[..at]);
            rest = &rest[at..];
            if let Some((name, after)) = slot(rest) {
                text.push_str(&inline(&of(name)));
                rest = after;
            } else {
                let end = rest.find("}}").map_or(rest.len(), |at| at + 2);
                text.push_str(&rest[..end]);
                rest = &rest[end..];
            }
        }
        segments.push(text + rest);
    }
    doc.url = segments.join("/");
}

/// A value put straight into the path must not open a new segment or cut into the query.
pub fn inside_segment(value: &str) -> String {
    value
        .replace('/', "%2F")
        .replace('?', "%3F")
        .replace('#', "%23")
}

/// Append matrix params (`;name=value`) to the end of the path.
pub fn add_matrix(url: &mut String, name: &str, value: &str) {
    url.push(';');
    url.push_str(&inside_segment(name));
    url.push('=');
    url.push_str(&inside_segment(value));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_placeholder_alone_in_a_segment_stays_editable() {
        let mut doc = RequestDoc {
            url: "{{baseUrl}}/a/{ma}.json/{tu}-{{x}}-{den}/{a.b}/{ma}".into(),
            path_params: vec![
                Field::new("tu", "1/2"),
                Field::new("ma", "7"),
                Field::new("thừa", ""),
            ],
            ..RequestDoc::default()
        };
        place_params(&mut doc, |one| {
            format!(
                "<{} {}>",
                one.name,
                inside_segment(one.value.as_deref().unwrap_or(""))
            )
        });
        assert_eq!(
            doc.url,
            "{{baseUrl}}/a/:ma.json/<tu 1%2F2>-{{x}}-<den >/<a.b >/:ma"
        );
        assert_eq!(doc.path_params, [Field::new("ma", "7")]);
        assert!(has_slot("{{ma}}/{ma}", "ma") && !has_slot("{{ma}}/{x}", "ma"));
    }
}
