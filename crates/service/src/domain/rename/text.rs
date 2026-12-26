//! Tìm những chỗ gọi một biến trong chữ và trong script. Không biết gì về workspace.

use std::ops::Range;

use s1post_dynamic::expression::uses_of;

/// Script chỉ gọi được biến của một loại nơi chứa bằng những đối tượng này.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Scopes {
    pub environment: bool,
    pub collection: bool,
    pub globals: bool,
}

/// Một chỗ gọi biến, và cách viết tên mới vào đó.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Use {
    pub range: Range<usize>,
    form: Form,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Form {
    Plain,
    /// Bên trong một chuỗi JavaScript dùng dấu nháy này.
    Quoted(char),
    /// `environment.tên`, tính cả dấu chấm.
    Member,
}

impl Use {
    pub fn written(&self, name: &str) -> String {
        let escaped = |quote: char| {
            let mut out = String::new();
            for letter in name.chars() {
                if letter == quote || letter == '\\' {
                    out.push('\\');
                }
                out.push(letter);
            }
            out
        };
        match self.form {
            Form::Plain => name.to_owned(),
            Form::Quoted(quote) => escaped(quote),
            Form::Member if is_identifier(name) => format!(".{name}"),
            Form::Member => format!("['{}']", escaped('\'')),
        }
    }
}

/// Mọi `{{tên}}`, kể cả tên nằm trong một biểu thức như `{{tên | base64}}`.
pub(super) fn in_template(text: &str, name: &str) -> Vec<Use> {
    let mut found = vec![];
    for token in s1post_model::variable_names(text) {
        let start = token.as_ptr() as usize - text.as_ptr() as usize;
        found.extend(uses_of(token, name).into_iter().map(|range| Use {
            range: start + range.start..start + range.end,
            form: Form::Plain,
        }));
    }
    found
}

/// Những gì thấy trong một script.
#[derive(Debug, Default)]
pub(super) struct InScript {
    pub uses: Vec<Use>,
    /// Có chỗ gọi biến bằng tên chỉ biết lúc chạy, như `pm.environment.get(ten)`.
    pub unsure: bool,
}

const METHODS: [&str; 5] = ["get", "set", "unset", "has", "replaceIn"];
const OLD_METHODS: [&str; 3] = [
    "getEnvironmentVariable",
    "setEnvironmentVariable",
    "clearEnvironmentVariable",
];
const OLD_GLOBALS: [&str; 3] = [
    "getGlobalVariable",
    "setGlobalVariable",
    "clearGlobalVariable",
];

pub(super) fn in_script(text: &str, name: &str, scopes: Scopes) -> InScript {
    let mut found = InScript {
        uses: in_template(text, name),
        unsure: false,
    };
    for (at, open) in text.char_indices() {
        match open {
            '(' if accessor(&text[..at]).is_some_and(|scope| scope.is_in(scopes)) => {
                match literal(&text[at + 1..]) {
                    Some((quote, range, value)) if value == name => found.uses.push(Use {
                        range: at + 1 + range.start..at + 1 + range.end,
                        form: Form::Quoted(quote),
                    }),
                    Some(_) => {}
                    None => found.unsure = true,
                }
            }
            '[' if old_object(&text[..at]).is_some_and(|scope| scope.is_in(scopes)) => {
                if let Some((quote, range, _)) =
                    literal(&text[at + 1..]).filter(|(.., value)| value == name)
                {
                    found.uses.push(Use {
                        range: at + 1 + range.start..at + 1 + range.end,
                        form: Form::Quoted(quote),
                    });
                }
            }
            '.' if old_object(&text[..at]).is_some_and(|scope| scope.is_in(scopes)) => {
                let after = &text[at + 1..];
                let end = after.find(|c| !is_letter(c)).unwrap_or(after.len());
                if after[..end] == *name && is_identifier(name) {
                    found.uses.push(Use {
                        range: at..at + 1 + end,
                        form: Form::Member,
                    });
                }
            }
            _ => {}
        }
    }
    found.uses.sort_by_key(|one| one.range.start);
    found.uses.dedup_by_key(|one| one.range.start);
    found
}

#[derive(Clone, Copy)]
enum Accessed {
    Environment,
    Collection,
    Globals,
    /// `pm.variables` đọc mọi nơi.
    Any,
}

impl Accessed {
    fn is_in(self, scopes: Scopes) -> bool {
        match self {
            Self::Environment => scopes.environment,
            Self::Collection => scopes.collection,
            Self::Globals => scopes.globals,
            Self::Any => true,
        }
    }
}

/// `before` kết thúc bằng tên của hàm đọc hay ghi biến không, như `pm.environment.get`.
fn accessor(before: &str) -> Option<Accessed> {
    let (before, method) = last_word(before)?;
    let (before, object) = last_word(before.trim_end().strip_suffix('.')?)?;
    if object == "postman" {
        return if OLD_METHODS.contains(&method) {
            Some(Accessed::Environment)
        } else {
            OLD_GLOBALS.contains(&method).then_some(Accessed::Globals)
        };
    }
    // `replaceIn` nhận cả một câu, và các `{{tên}}` trong đó đã được tìm riêng.
    if !METHODS.contains(&method) || method == "replaceIn" {
        return None;
    }
    let (_, root) = last_word(before.trim_end().strip_suffix('.')?)?;
    if root != "pm" {
        return None;
    }
    match object {
        "environment" => Some(Accessed::Environment),
        "collectionVariables" => Some(Accessed::Collection),
        "globals" => Some(Accessed::Globals),
        "variables" => Some(Accessed::Any),
        _ => None,
    }
}

/// Biến toàn cục `environment` và `globals` của Postman đời cũ, không phải `pm.environment`.
fn old_object(before: &str) -> Option<Accessed> {
    let (rest, object) = last_word(before)?;
    if rest.trim_end().ends_with('.') {
        return None;
    }
    match object {
        "environment" => Some(Accessed::Environment),
        "globals" => Some(Accessed::Globals),
        _ => None,
    }
}

fn last_word(text: &str) -> Option<(&str, &str)> {
    let text = text.trim_end();
    let start = text
        .char_indices()
        .rev()
        .take_while(|(_, c)| is_letter(*c))
        .last()?
        .0;
    Some((&text[..start], &text[start..]))
}

/// Chuỗi đứng ngay đầu `text`, với vị trí của phần giữa hai dấu nháy.
fn literal(text: &str) -> Option<(char, Range<usize>, String)> {
    let skipped = text.len() - text.trim_start().len();
    let quote = text[skipped..].chars().next()?;
    if !matches!(quote, '\'' | '"' | '`') {
        return None;
    }
    let start = skipped + 1;
    let mut value = String::new();
    let mut letters = text[start..].char_indices();
    while let Some((at, letter)) = letters.next() {
        match letter {
            '\\' => value.push(letters.next()?.1),
            // `${…}` thì phải chạy mới biết.
            '$' if quote == '`' => return None,
            _ if letter == quote => return Some((quote, start..start + at, value)),
            _ => value.push(letter),
        }
    }
    None
}

fn is_letter(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_' || letter == '$'
}

fn is_identifier(name: &str) -> bool {
    name.chars().all(is_letter) && !name.starts_with(|c: char| c.is_numeric()) && !name.is_empty()
}

/// Chữ sau khi viết tên mới vào mọi chỗ gọi.
pub(super) fn renamed(text: &str, uses: &[Use], name: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    for one in uses {
        out.push_str(&text[copied..one.range.start]);
        out.push_str(&one.written(name));
        copied = one.range.end;
    }
    out + &text[copied..]
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Scopes = Scopes {
        environment: true,
        collection: true,
        globals: true,
    };

    #[test]
    fn templates_change_everywhere_and_nothing_else_does() {
        let text =
            "{{host}}/{{ghost}}/host/{{a{{host}}}}?x={{host | base64}}&y={{t|hmacSha256(host)}}";
        let uses = in_template(text, "host");
        assert_eq!(
            renamed(text, &uses, "máy chủ"),
            "{{máy chủ}}/{{ghost}}/host/{{a{{máy chủ}}}}?x={{máy chủ | base64}}&y={{t|hmacSha256(máy chủ)}}"
        );
    }

    #[test]
    fn scripts_change_through_every_way_to_reach_a_variable() {
        for (before, after) in [
            ("pm.environment.get('host')", "pm.environment.get('it\\'s')"),
            (
                "pm.environment.set(\"host\", 1)",
                "pm.environment.set(\"it's\", 1)",
            ),
            (
                "pm\n  .collectionVariables\n  .has( `host` )",
                "pm\n  .collectionVariables\n  .has( `it's` )",
            ),
            ("pm.globals.unset('host')", "pm.globals.unset('it\\'s')"),
            (
                "pm.variables.replaceIn('{{host}}/a')",
                "pm.variables.replaceIn('{{it's}}/a')",
            ),
            (
                "postman.setEnvironmentVariable('host', 2)",
                "postman.setEnvironmentVariable('it\\'s', 2)",
            ),
            (
                "environment.host + environment['host']",
                "environment['it\\'s'] + environment['it\\'s']",
            ),
        ] {
            let found = in_script(before, "host", ALL);
            assert!(!found.unsure, "{before}");
            assert_eq!(renamed(before, &found.uses, "it's"), after);
        }
        let member = "environment.host.length";
        assert_eq!(
            renamed(member, &in_script(member, "host", ALL).uses, "server"),
            "environment.server.length"
        );
    }

    #[test]
    fn scripts_keep_what_only_looks_like_the_variable() {
        for text in [
            "const host = 'host'; get('host')",
            "pm.request.headers.get('host')",
            "pm.iterationData.get('host')",
            "my.environment.host",
            "pm.environment.get('hostname')",
            "pm.environment.name",
        ] {
            let found = in_script(text, "host", ALL);
            assert!(found.uses.is_empty() && !found.unsure, "{text}: {found:?}");
        }
        let one = Scopes {
            collection: true,
            ..Scopes::default()
        };
        assert!(
            in_script("pm.environment.get('host')", "host", one)
                .uses
                .is_empty()
        );
        assert_eq!(
            in_script("pm.variables.get('host')", "host", one)
                .uses
                .len(),
            1
        );
    }

    #[test]
    fn a_name_known_only_while_running_is_pointed_out() {
        for text in [
            "pm.environment.get(ten)",
            "pm.environment.get(`${x}host`)",
            "pm.variables.set(k, 1)",
        ] {
            assert!(in_script(text, "host", ALL).unsure, "{text}");
        }
    }
}
