//! A location in a store written as one line of text: `path/to[?version=…][#field]`.

use std::fmt;

use crate::Kind;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Place {
    pub path: String,
    pub version: Option<String>,
    /// A name without a leading `/` is a key; with a leading `/` it is a JSON Pointer.
    pub field: Option<String>,
    /// The path is the whole line, with nothing to encode.
    whole: bool,
}

impl Place {
    pub fn read(kind: Kind, text: &str) -> Result<Self, String> {
        let text = text.trim();
        if text.is_empty() {
            return Err("enter the location in the store".into());
        }
        if kind.takes_whole_line() {
            return Ok(Self {
                path: text.to_owned(),
                version: None,
                field: None,
                whole: true,
            });
        }
        let (front, field) = match text.split_once('#') {
            Some((front, field)) => (front, Some(field.to_owned())),
            None => (text, None),
        };
        let (path, query) = match front.split_once('?') {
            Some((path, query)) => (path, Some(query)),
            None => (front, None),
        };
        let version = match query {
            None => None,
            Some(query) => match query.strip_prefix("version=") {
                Some(version) if !version.is_empty() => Some(version.to_owned()),
                _ => {
                    return Err(format!(
                        "only version=… can follow ?, not \"{query}\". For a path that contains \
                            ?, write %3F"
                    ));
                }
            },
        };
        let path = unescape(path);
        if path.is_empty() {
            return Err("no path before # or ?".into());
        }
        Ok(Self {
            path,
            version,
            field: field.filter(|field| !field.is_empty()),
            whole: false,
        })
    }

    /// The same location, with the full path.
    pub(crate) fn with_path(&self, path: String) -> Self {
        Self {
            path,
            ..self.clone()
        }
    }

    pub fn with_field(&self, name: &str) -> Self {
        // A name starting with `/` written as is would be read as a JSON Pointer, and an empty name
        // would look like no field at all.
        let field = match name.is_empty() || name.starts_with('/') {
            true => format!("/{}", name.replace('~', "~0").replace('/', "~1")),
            false => name.to_owned(),
        };
        Self {
            field: Some(field),
            ..self.clone()
        }
    }

    /// The part that points to the document, without the field. Fields of one document share one
    /// fetch.
    pub fn document_only(&self) -> Self {
        Self {
            field: None,
            ..self.clone()
        }
    }
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.whole {
            return f.write_str(&self.path);
        }
        f.write_str(&escape(&self.path))?;
        if let Some(version) = &self.version {
            write!(f, "?version={version}")?;
        }
        if let Some(field) = &self.field {
            write!(f, "#{field}")?;
        }
        Ok(())
    }
}

/// A path placed into a location needs `%`, `?` and `#` written as codes.
pub(crate) fn escape(path: &str) -> String {
    path.replace('%', "%25")
        .replace('?', "%3F")
        .replace('#', "%23")
}

/// Only the three codes the app writes itself. A lone `%` is left alone.
pub(crate) fn unescape(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    let mut rest = path;
    while let Some(at) = rest.find('%') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let known = [("%25", '%'), ("%3F", '?'), ("%3f", '?'), ("%23", '#')];
        match known.iter().find(|(code, _)| rest.starts_with(code)) {
            Some((code, letter)) => {
                out.push(*letter);
                rest = &rest[code.len()..];
            }
            None => {
                out.push('%');
                rest = &rest[1..];
            }
        }
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Place {
        Place::read(Kind::HashiCorp, text).unwrap()
    }

    #[test]
    fn a_place_is_written_back_as_it_was_read() {
        for text in [
            "secret/app/prod#password",
            "kv2:kv:app/prod?version=3#/a/0/b",
            "raw:database/creds/ro#username",
            "arn:aws:ssm:eu-west-1:1:parameter/app-AbC?version=AWSPREVIOUS",
            "ssm:/đường dẫn/khóa 🔑",
            "secret/100%25/a%3Fb%23c#trường có dấu #",
        ] {
            assert_eq!(read(text).to_string(), text);
        }
        let place = read("  secret/a%23b?version=2#k  ");
        assert_eq!(place.path, "secret/a#b");
        assert_eq!(place.version.as_deref(), Some("2"));
        assert_eq!(place.field.as_deref(), Some("k"));
        assert_eq!(place.document_only().to_string(), "secret/a%23b?version=2");
        assert_eq!(read("secret/50%").path, "secret/50%");
        assert_eq!(
            read("a").with_field("/x~y").to_string(),
            "a#/~1x~0y",
            "a field name starting with / is not read as a JSON Pointer"
        );
        assert_eq!(read("a").with_field("").to_string(), "a#/");
    }

    #[test]
    fn one_password_and_commands_keep_the_whole_line() {
        for kind in [Kind::OnePassword, Kind::Command] {
            let text = "op://Kho/Mục #1/one-time password?attribute=otp";
            let place = Place::read(kind, text).unwrap();
            assert_eq!((place.path.as_str(), place.field.as_deref()), (text, None));
            assert_eq!(place.to_string(), text);
        }
    }

    #[test]
    fn a_half_written_place_is_refused() {
        for text in ["", "   ", "#k", "a?b=1", "a?version="] {
            assert!(Place::read(Kind::Aws, text).is_err(), "{text}");
        }
    }
}
