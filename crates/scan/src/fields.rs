//! Secrets recognised by where they stand: a field with a sensitive name, a name and value pair in free
//! text, a password in a URL.

use std::ops::Range;

use crate::{
    Candidate, Confidence, Context, benign, random,
    rule::{CONNECTION, FIELD, RANDOM, URL_PASSWORD},
};

type IsSecret<'a> = &'a dyn Fn(&str) -> bool;

/// Words that precede the key in an authentication header.
const SCHEMES: [&str; 6] = ["basic", "bearer", "token", "apikey", "oauth", "ntlm"];
const COOKIE_ATTRIBUTES: [&str; 6] = [
    "path", "domain", "expires", "max-age", "samesite", "priority",
];
/// A longer quoted string is not a value typed by hand.
const LONGEST_LITERAL: usize = 4096;
const SHORTEST_TYPED: usize = 4;
const SHORTEST_COOKIE: usize = 8;

pub fn find(text: &str, context: Context<'_>, is_secret: IsSecret<'_>, found: &mut Vec<Candidate>) {
    url_passwords(text, found);
    let mut reader = Reader {
        text,
        is_secret,
        found,
    };
    match context {
        Context::Field(name) => {
            reader.field(name, 0..text.len());
            // One variable may hold a whole JSON fragment or a connection string.
            reader.quoted_pairs(false);
            reader.bare_pairs(Bare::Equals);
        }
        Context::Secret(name) => reader.secret(name, 0..text.len()),
        Context::Url => reader.bare_pairs(Bare::Equals),
        Context::Text => {
            reader.quoted_pairs(false);
            reader.bare_pairs(Bare::Both);
            reader.elements();
        }
        Context::Code => {
            reader.quoted_pairs(true);
            reader.bare_pairs(Bare::Quoted);
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Bare {
    /// Only `name=value`.
    Equals,
    /// Also `Name: value` at the start of a line.
    Both,
    /// Source code: the value has to be quoted, `token = getToken()` does not count.
    Quoted,
}

struct Reader<'t, 'a> {
    text: &'t str,
    is_secret: IsSecret<'a>,
    found: &'a mut Vec<Candidate>,
}

impl<'t> Reader<'t, '_> {
    /// A field called `name` whose value sits at `at`.
    fn field(&mut self, name: &str, at: Range<usize>) {
        let value = &self.text[at.clone()];
        let lower = name.to_ascii_lowercase();
        if lower == "cookie" || lower == "set-cookie" {
            self.cookies(at);
            return;
        }
        if (self.is_secret)(name) {
            self.secret(name, at);
            return;
        }
        let part = secret_part(value);
        if random::is_random(&value[part.clone()]) && !names_identifier(&lower) {
            let range = at.start + part.start..at.start + part.end;
            self.found
                .push(Candidate::new(RANDOM, Confidence::Low, range));
        }
    }

    /// A secret field whose value sits at `at`.
    fn secret(&mut self, name: &str, at: Range<usize>) {
        let value = &self.text[at.clone()];
        let part = secret_part(value);
        if is_typed_secret(name, &value[part.clone()]) {
            let range = at.start + part.start..at.start + part.end;
            self.found
                .push(Candidate::new(FIELD, Confidence::Medium, range));
        }
    }

    fn cookies(&mut self, at: Range<usize>) {
        let mut start = at.start;
        for pair in self.text[at].split(';') {
            if let Some((name, value)) = pair.split_once('=') {
                let from = start + name.len() + 1;
                let is_cookie = !COOKIE_ATTRIBUTES
                    .iter()
                    .any(|word| name.trim().eq_ignore_ascii_case(word));
                // Most cookies only remember a choice, such as `theme=dark-mode`.
                let is_login =
                    (self.is_secret)(name) || names_session(name) || random::is_id(value);
                if is_cookie
                    && is_login
                    && value.len() >= SHORTEST_COOKIE
                    && !benign::is_benign(value)
                {
                    let range = from..from + value.len();
                    self.found
                        .push(Candidate::new(FIELD, Confidence::Medium, range));
                }
            }
            start += pair.len() + 1;
        }
    }

    /// `"name": "value"`, and in source code also `set("name", "value")`.
    fn quoted_pairs(&mut self, is_code: bool) {
        let bytes = self.text.as_bytes();
        let mut at = 0;
        while at < bytes.len() {
            let Some(name) = literal(self.text, at) else {
                at += 1;
                continue;
            };
            at = name.end + 1;
            let after = skip_blank(self.text, at);
            let joins = bytes
                .get(after)
                .is_some_and(|byte| *byte == b':' || *byte == b'=' || is_code && *byte == b',');
            if !joins {
                continue;
            }
            let start = skip_blank(self.text, after + 1);
            let Some(value) = literal(self.text, start) else {
                continue;
            };
            if (self.is_secret)(&self.text[name.clone()]) {
                self.field(&self.text[name], value.clone());
                at = value.end + 1;
            }
        }
    }

    /// `name=value` in a form, connection string or config file; `Name: value` at the start of a line.
    fn bare_pairs(&mut self, bare: Bare) {
        let bytes = self.text.as_bytes();
        let mut done = 0;
        for (at, byte) in bytes.iter().enumerate() {
            let is_equals = *byte == b'=';
            if at < done || !(is_equals || *byte == b':' && bare == Bare::Both) {
                continue;
            }
            let next = bytes.get(at + 1);
            let is_compare =
                is_equals && (next == Some(&b'=') || at > 0 && b"=!<>".contains(&bytes[at - 1]));
            if is_compare || !is_equals && next == Some(&b'/') {
                continue;
            }
            let Some(name) = name_before(self.text, at) else {
                continue;
            };
            // `curl -H 'Authorization: Bearer …'` pasted into documentation.
            let quote = name.start.checked_sub(1).map(|before| bytes[before]);
            let quote = quote.filter(|quote| !is_equals && b"\"'".contains(quote));
            if !is_equals && quote.is_none() && !starts_line(self.text, name.start) {
                continue;
            }
            if !(self.is_secret)(&self.text[name.clone()]) {
                continue;
            }
            let start = skip_blank(self.text, at + 1);
            let value = match literal(self.text, start) {
                Some(value) => value,
                None if bare == Bare::Quoted => continue,
                None if is_equals => start..start + bare_length(&self.text[start..]),
                None => line_value(self.text, start, quote),
            };
            done = value.end;
            self.field(&self.text[name], value);
        }
    }

    /// `<name>value</name>`.
    fn elements(&mut self) {
        let mut from = 0;
        while let Some(open) = self.text[from..].find('<').map(|at| from + at) {
            from = open + 1;
            let Some(length) = self.text[from..].find(['>', '<']) else {
                return;
            };
            let close = from + length;
            let tag = self.text[from..close].split_whitespace().next();
            let Some(tag) = tag.filter(|tag| !tag.starts_with(['/', '!', '?'])) else {
                continue;
            };
            let Some(length) = self.text[close + 1..].find('<') else {
                return;
            };
            let value = close + 1..close + 1 + length;
            let name = tag.rsplit(':').next().unwrap_or(tag);
            if self.text[value.end + 1..].starts_with('/') && (self.is_secret)(name) {
                self.field(name, value);
            }
        }
    }
}

/// Names of identifiers, hashes and versions: random, but meant to be public.
fn names_identifier(lower: &str) -> bool {
    const MARKS: [&str; 9] = [
        "etag",
        "none-match",
        "if-match",
        "hash",
        "checksum",
        "digest",
        "integrity",
        "trace",
        "cf-ray",
    ];
    let word = lower.trim_end_matches(|c: char| c.is_ascii_digit() || c == '-');
    word.ends_with("id") || MARKS.iter().any(|mark| lower.contains(mark))
}

/// `PHPSESSID`, `laravel_session`, `.AspNetCore.Identity`: names of cookies that hold a sign-in session.
fn names_session(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    ["sess", "auth", "identity", "remember", "login"]
        .iter()
        .any(|mark| name.contains(mark))
}

/// The part of a value that is the key: whitespace and a leading word such as `Bearer` removed.
fn secret_part(value: &str) -> Range<usize> {
    let start = value.len() - value.trim_start().len();
    let trimmed = value.trim();
    let scheme = trimmed.split_once(' ').filter(|(scheme, _)| {
        SCHEMES
            .iter()
            .any(|known| scheme.eq_ignore_ascii_case(known))
    });
    let skipped = scheme.map_or(0, |(scheme, rest)| {
        scheme.len() + 1 + rest.len() - rest.trim_start().len()
    });
    start + skipped..start + trimmed.len()
}

/// Any literal in a field with a sensitive name is worth reporting, except what is clearly not a key.
fn is_typed_secret(name: &str, value: &str) -> bool {
    let is_code = value.chars().all(|c| c.is_ascii_digit()) && value.len() <= 6;
    let name = name.to_lowercase();
    let holds_codes = ["pass", "pin", "pwd", "otp", "mật"]
        .iter()
        .any(|word| name.contains(word));
    let is_sentence = value.contains(char::is_whitespace)
        && (!value.contains(|c: char| c.is_ascii_digit()) || value.split_whitespace().count() > 3);
    let is_place = ["http://", "https://", "./", "../", "/", "~/"]
        .iter()
        .any(|start| value.starts_with(start));
    let is_scheme = SCHEMES
        .iter()
        .any(|scheme| value.eq_ignore_ascii_case(scheme));
    let plain_number = is_code && !holds_codes;
    let written_out = value.chars().count() >= SHORTEST_TYPED && !benign::is_benign(value);
    written_out && !(plain_number || is_sentence || is_place || is_scheme)
}

/// The quoted text that starts at `at`, on a single line.
fn literal(text: &str, at: usize) -> Option<Range<usize>> {
    let bytes = text.as_bytes();
    let quote = *bytes.get(at).filter(|byte| b"\"'`".contains(byte))?;
    let mut end = at + 1;
    let limit = bytes.len().min(at + LONGEST_LITERAL);
    while end < limit {
        match bytes[end] {
            b'\\' => end += 1,
            b'\n' => return None,
            byte if byte == quote => return Some(at + 1..end),
            _ => {}
        }
        end += 1;
    }
    None
}

fn skip_blank(text: &str, at: usize) -> usize {
    let rest = text.get(at..).unwrap_or_default();
    at + rest.len() - rest.trim_start_matches([' ', '\t']).len()
}

/// The name right before the separator at `at`.
fn name_before(text: &str, at: usize) -> Option<Range<usize>> {
    let head = text[..at].trim_end_matches([' ', '\t']);
    let is_name = |c: char| c.is_alphanumeric() || "_-.[]".contains(c);
    let start = head.trim_end_matches(is_name).len();
    (start < head.len()).then_some(start..head.len())
}

fn starts_line(text: &str, at: usize) -> bool {
    let head = text[..at].trim_end_matches([' ', '\t', '-']);
    head.is_empty() || head.ends_with('\n')
}

/// An unquoted value after `=`: up to the end of the word.
fn bare_length(text: &str) -> usize {
    let ends = |c: char| c.is_whitespace() || "&;,\"'<>)}".contains(c);
    text.find(ends).unwrap_or(text.len())
}

/// The rest of the line after `Name:`, up to the closing quote when the whole pair is quoted.
fn line_value(text: &str, start: usize, quote: Option<u8>) -> Range<usize> {
    let rest = &text[start..];
    let ends =
        |c: char| c == '\n' || c == '\r' || quote.is_some_and(|quote| c == char::from(quote));
    let line = rest.split(ends).next().unwrap_or(rest);
    let line = line.trim_end().trim_end_matches([',', '"', '\'']);
    start..start + line.len()
}

/// Schemes where a password in the URL belongs to a service, not to a web page.
const SERVICES: [&str; 16] = [
    "postgres",
    "postgresql",
    "mysql",
    "mariadb",
    "mongodb",
    "mongodb+srv",
    "redis",
    "rediss",
    "amqp",
    "amqps",
    "sqlserver",
    "clickhouse",
    "ldap",
    "ldaps",
    "smtp",
    "smtps",
];
/// Default passwords of services that run on this very machine.
const LOCAL_DEFAULTS: [&str; 5] = ["postgres", "root", "admin", "guest", "123456"];

fn url_passwords(text: &str, found: &mut Vec<Candidate>) {
    let mut from = 0;
    while let Some(at) = text[from..].find("://").map(|at| from + at) {
        let start = at + 3;
        from = start;
        let is_scheme = |c: char| c.is_ascii_alphanumeric() || "+.-".contains(c);
        let scheme = &text[text[..at].trim_end_matches(is_scheme).len()..at];
        let ends = |c: char| c.is_whitespace() || "/?#\"'<>`\\".contains(c);
        let rest = &text[start..];
        let authority = &rest[..rest.find(ends).unwrap_or(rest.len())];
        let Some((login, host)) = authority.rsplit_once('@') else {
            continue;
        };
        let is_web = scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https");
        let secret = match login.split_once(':') {
            Some((user, password)) => Some((start + user.len() + 1, password)),
            // `https://<token>@host`.
            None if is_web && looks_like_token(login) => Some((start, login)),
            None => None,
        };
        let Some((at, secret)) = secret else {
            continue;
        };
        let is_local = host.starts_with("localhost") || host.starts_with("127.0.0.1");
        if secret.is_empty()
            || benign::is_benign(secret)
            || is_local && LOCAL_DEFAULTS.contains(&secret)
        {
            continue;
        }
        let rule = if SERVICES.contains(&scheme) {
            CONNECTION
        } else {
            URL_PASSWORD
        };
        found.push(Candidate::new(
            rule,
            Confidence::High,
            at..at + secret.len(),
        ));
    }
}

fn looks_like_token(login: &str) -> bool {
    login.len() >= 16
        && login.contains(|c: char| c.is_ascii_digit())
        && login.contains(|c: char| c.is_ascii_alphabetic())
}
