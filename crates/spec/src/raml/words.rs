//! RAML string functions, such as `<<name | !singularize>>`.

pub(super) fn change(text: &str, function: &str) -> String {
    match function.trim_start_matches('!') {
        "singularize" => singular(text),
        "pluralize" => plural(text),
        "uppercase" => text.to_uppercase(),
        "lowercase" => text.to_lowercase(),
        "lowercamelcase" => {
            let whole = camel(text);
            let mut letters = whole.chars();
            let first = letters.next().into_iter().flat_map(char::to_lowercase);
            first.chain(letters).collect()
        }
        "uppercamelcase" => camel(text),
        "lowerunderscorecase" => split(text).join("_").to_lowercase(),
        "upperunderscorecase" => split(text).join("_").to_uppercase(),
        "lowerhyphencase" => split(text).join("-").to_lowercase(),
        "upperhyphencase" => split(text).join("-").to_uppercase(),
        _ => text.to_owned(),
    }
}

const IRREGULAR: [(&str, &str); 6] = [
    ("person", "people"),
    ("child", "children"),
    ("man", "men"),
    ("woman", "women"),
    ("mouse", "mice"),
    ("datum", "data"),
];

fn singular(text: &str) -> String {
    if let Some((one, _)) = IRREGULAR.iter().find(|(_, many)| *many == text) {
        return (*one).to_owned();
    }
    let cut = |end: &str, new: &str| {
        let start = text.strip_suffix(end).filter(|start| !start.is_empty());
        start.map(|start| format!("{start}{new}"))
    };
    if ["ss", "us", "is"].iter().any(|end| text.ends_with(end)) {
        return text.to_owned();
    }
    cut("ies", "y")
        .or_else(|| cut("sses", "ss"))
        .or_else(|| cut("shes", "sh"))
        .or_else(|| cut("ches", "ch"))
        .or_else(|| cut("xes", "x"))
        .or_else(|| cut("s", ""))
        .unwrap_or_else(|| text.to_owned())
}

fn plural(text: &str) -> String {
    if let Some((_, many)) = IRREGULAR.iter().find(|(one, _)| *one == text) {
        return (*many).to_owned();
    }
    let before_y = text.strip_suffix('y').filter(|start| {
        let last = start.chars().last();
        last.is_some_and(|c| !"aeiou".contains(c))
    });
    if let Some(start) = before_y {
        return format!("{start}ies");
    }
    if ["s", "x", "sh", "ch"].iter().any(|end| text.ends_with(end)) {
        return format!("{text}es");
    }
    format!("{text}s")
}

fn camel(text: &str) -> String {
    let words = split(text);
    words
        .iter()
        .flat_map(|word| {
            let mut letters = word.chars();
            let first = letters.next().into_iter().flat_map(char::to_uppercase);
            first.chain(letters).collect::<Vec<_>>()
        })
        .collect()
}

/// `userId` and `user-id` are both two words.
fn split(text: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    let mut was_lower = false;
    for c in text.chars() {
        if !c.is_alphanumeric() {
            words.push(String::new());
            was_lower = false;
            continue;
        }
        if c.is_uppercase() && was_lower {
            words.push(String::new());
        }
        was_lower = c.is_lowercase() || c.is_numeric();
        if let Some(word) = words.last_mut() {
            word.push(c);
        }
    }
    words.retain(|word| !word.is_empty());
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_change_as_raml_describes() {
        for (text, function, expected) in [
            ("users", "!singularize", "user"),
            ("categories", "!singularize", "category"),
            ("boxes", "!singularize", "box"),
            ("status", "!singularize", "status"),
            ("people", "!singularize", "person"),
            ("city", "!pluralize", "cities"),
            ("user", "!pluralize", "users"),
            ("userId", "!uppercase", "USERID"),
            ("user-id", "!lowercamelcase", "userId"),
            ("userId", "!uppercamelcase", "UserId"),
            ("userId", "!lowerunderscorecase", "user_id"),
            ("userId", "!upperhyphencase", "USER-ID"),
            ("giữ", "!khongbiet", "giữ"),
        ] {
            assert_eq!(change(text, function), expected, "{text} {function}");
        }
    }
}
