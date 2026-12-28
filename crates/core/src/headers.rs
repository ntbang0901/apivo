use serde::{Deserialize, Serialize};

/// One header, with the letter case the user typed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Header {
    pub name: String,
    pub value: String,
}

/// An ordered header list that allows repeated names.
///
/// Lookups ignore case, but names are kept as they were added.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Headers(Vec<Header>);

impl Headers {
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends, leaving headers of the same name in place.
    pub fn push(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.0.push(Header {
            name: name.into(),
            value: value.into(),
        });
    }

    /// Replaces every header of this name with one, placed where the first one was.
    /// Appends when there is none.
    pub fn set(&mut self, name: impl Into<String>, value: impl Into<String>) {
        let header = Header {
            name: name.into(),
            value: value.into(),
        };
        match self.position(&header.name) {
            Some(at) => {
                let name = header.name.clone();
                self.0[at] = header;
                let mut index = 0;
                self.0.retain(|h| {
                    let keep = index <= at || !h.name.eq_ignore_ascii_case(&name);
                    index += 1;
                    keep
                });
            }
            None => self.0.push(header),
        }
    }

    /// Removes every header of this name. Returns whether anything was removed.
    pub fn remove(&mut self, name: &str) -> bool {
        let before = self.0.len();
        self.0.retain(|h| !h.name.eq_ignore_ascii_case(name));
        self.0.len() != before
    }

    /// The value of the first header with this name.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.position(name).map(|at| self.0[at].value.as_str())
    }

    pub fn get_all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a str> {
        self.0
            .iter()
            .filter(move |h| h.name.eq_ignore_ascii_case(name))
            .map(|h| h.value.as_str())
    }

    pub fn contains(&self, name: &str) -> bool {
        self.position(name).is_some()
    }

    pub fn iter(&self) -> std::slice::Iter<'_, Header> {
        self.0.iter()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn position(&self, name: &str) -> Option<usize> {
        self.0
            .iter()
            .position(|h| h.name.eq_ignore_ascii_case(name))
    }
}

/// The charset named in a `Content-Type` value.
pub fn charset(content_type: &str) -> Option<&str> {
    content_type.split(';').skip(1).find_map(|param| {
        let (name, value) = param.split_once('=')?;
        let value = value.trim().trim_matches('"');
        name.trim().eq_ignore_ascii_case("charset").then_some(value)
    })
}

impl<N: Into<String>, V: Into<String>> FromIterator<(N, V)> for Headers {
    fn from_iter<I: IntoIterator<Item = (N, V)>>(items: I) -> Self {
        let mut headers = Self::new();
        for (name, value) in items {
            headers.push(name, value);
        }
        headers
    }
}

impl<'a> IntoIterator for &'a Headers {
    type Item = &'a Header;
    type IntoIter = std::slice::Iter<'a, Header>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Headers {
        [("X-Foo", "1"), ("host", "a"), ("x-foo", "2"), ("Z", "3")]
            .into_iter()
            .collect()
    }

    fn names(headers: &Headers) -> Vec<&str> {
        headers.iter().map(|h| h.name.as_str()).collect()
    }

    #[test]
    fn keeps_order_and_letter_case() {
        assert_eq!(names(&sample()), ["X-Foo", "host", "x-foo", "Z"]);
    }

    #[test]
    fn finds_names_in_any_letter_case() {
        let headers = sample();
        assert_eq!(headers.get("HOST"), Some("a"));
        assert_eq!(headers.get_all("X-FOO").collect::<Vec<_>>(), ["1", "2"]);
        assert!(!headers.contains("missing"));
    }

    #[test]
    fn set_replaces_every_duplicate_in_place() {
        let mut headers = sample();
        headers.set("X-FOO", "9");
        assert_eq!(names(&headers), ["X-FOO", "host", "Z"]);
        assert_eq!(headers.get("x-foo"), Some("9"));
    }

    #[test]
    fn set_appends_when_the_name_is_new() {
        let mut headers = sample();
        headers.set("New", "v");
        assert_eq!(names(&headers), ["X-Foo", "host", "x-foo", "Z", "New"]);
    }

    #[test]
    fn remove_reports_whether_anything_was_removed() {
        let mut headers = sample();
        assert!(headers.remove("X-FOO"));
        assert!(!headers.remove("X-FOO"));
        assert_eq!(names(&headers), ["host", "Z"]);
    }
}
