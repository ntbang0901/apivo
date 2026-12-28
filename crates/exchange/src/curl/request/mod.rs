//! Build a request from the flags read.

mod content;
mod finish;

use s1post_store::{Field, HttpChoice, PartDoc, RequestDoc, SendSettings};

use super::{
    auth::Login,
    body::Piece,
    flags::{self, Argument},
    form,
    shell::Input,
};
use crate::Unreadable;

/// One command becomes several requests with several addresses, or with `--next`.
pub(super) fn read(
    words: &[String],
    input: Option<&Input>,
    notes: &mut Vec<String>,
) -> Result<Vec<RequestDoc>, Unreadable> {
    let arguments = flags::arguments(words)?;
    let mut requests = vec![];
    for segment in arguments.split(|one| matches!(one, Argument::Flag("next", _))) {
        let mut draft = Draft::default();
        for argument in segment {
            draft.take(argument, input)?;
        }
        requests.extend(draft.finish()?);
        for note in draft.notes {
            if !notes.contains(&note) {
                notes.push(note);
            }
        }
    }
    Ok(requests)
}

#[derive(Default)]
struct Draft {
    urls: Vec<String>,
    method: Option<String>,
    head: bool,
    get: bool,
    headers: Vec<Field>,
    /// Headers from dedicated flags such as `-A`. A `-H` of the same name always wins, before or after.
    defaults: Vec<Field>,
    data: Vec<Piece>,
    query: Vec<Piece>,
    parts: Vec<PartDoc>,
    upload: Option<String>,
    login: Login,
    cookies: Vec<String>,
    globoff: bool,
    settings: SendSettings,
    notes: Vec<String>,
}

impl Draft {
    fn take(&mut self, argument: &Argument, input: Option<&Input>) -> Result<(), Unreadable> {
        let (name, value) = match argument {
            Argument::Flag(name, value) => (*name, value.as_str()),
            Argument::Url(url) => {
                self.urls.push(url.clone());
                return Ok(());
            }
            Argument::Note(text) => {
                self.notes.push(text.clone());
                return Ok(());
            }
        };
        let settings = &mut self.settings;
        match name {
            "url" => self.urls.push(value.to_owned()),
            "request" if value.is_empty() => {}
            "request" => self.method = Some(value.to_owned()),
            "header" => self.header(value),
            "data" | "data-ascii" => {
                let piece = self.data_or_file(value, input, |text| text.replace(['\r', '\n'], ""));
                self.data.extend(piece);
            }
            "data-raw" => self.data.push(Piece::Raw(value.to_owned())),
            "data-binary" => {
                let piece = self.data_or_file(value, input, |text| text);
                self.data.extend(piece);
            }
            "json" => {
                let piece = self.data_or_file(value, input, |text| text);
                self.data.extend(piece.map(|piece| match piece {
                    Piece::Raw(text) => Piece::Json(text),
                    other => other,
                }));
                self.default_header("Content-Type", "application/json");
                self.default_header("Accept", "application/json");
            }
            "data-urlencode" => {
                let piece = self.plain(value);
                self.data.extend(piece);
            }
            "url-query" => {
                let piece = match value.strip_prefix('+') {
                    Some(raw) => Some(Piece::Raw(raw.to_owned())),
                    None => self.plain(value),
                };
                self.query.extend(piece);
            }
            "form" => {
                let part = form::part(value, input, &mut self.notes)?;
                self.parts.push(part);
            }
            "form-string" => self.parts.push(form::literal(value)?),
            "upload-file" => self.upload = Some(value.to_owned()),
            "cookie" if value.contains('=') => self.cookies.push(value.to_owned()),
            "cookie" => self.notes.push(format!(
                "cookies were not read from file {value}; the app uses the workspace cookie jar"
            )),
            "user-agent" if value.is_empty() => self.hide("user-agent"),
            "user-agent" => self.default_header("User-Agent", value),
            "referer" => {
                let referer = value.trim_end_matches(";auto");
                if !referer.is_empty() {
                    self.default_header("Referer", referer);
                }
            }
            "range" => self.default_header("Range", &format!("bytes={value}")),
            "head" => self.head = true,
            "get" => self.get = true,
            "globoff" => self.globoff = true,
            "insecure" => settings.verify_tls = Some(false),
            "location" => settings.follow_redirects = Some(true),
            "location-trusted" => {
                settings.follow_redirects = Some(true);
                settings.keep_authorization = Some(true);
            }
            "post301" | "post302" | "post303" => settings.keep_method = Some(true),
            // `-1` means no limit, which the app does not offer.
            "max-redirs" => settings.max_redirects = value.parse().ok(),
            "max-time" => match value.parse::<f64>() {
                Ok(seconds) => settings.timeout_ms = Some((seconds * 1000.0).round() as u32),
                Err(_) => {
                    return Err(Unreadable::new(format!(
                        "--max-time {value} is not a number"
                    )));
                }
            },
            "http1.1" => settings.http_version = Some(HttpChoice::Http1),
            "http2" => settings.http_version = Some(HttpChoice::Auto),
            "http2-prior-knowledge" => settings.http_version = Some(HttpChoice::Http2),
            "tlsv1.1" => self.without_tls(&["TLSv1"]),
            "tlsv1.2" => self.without_tls(&["TLSv1", "TLSv1_1"]),
            "tlsv1.3" => self.without_tls(&["TLSv1", "TLSv1_1", "TLSv1_2"]),
            "tls-max" => match value {
                "1.0" => self.without_tls(&["TLSv1_1", "TLSv1_2", "TLSv1_3"]),
                "1.1" => self.without_tls(&["TLSv1_2", "TLSv1_3"]),
                "1.2" => self.without_tls(&["TLSv1_3"]),
                _ => {}
            },
            "ciphers" => {
                let names = value.split([':', ',', ' ']).filter(|name| !name.is_empty());
                settings.ciphers = names.map(str::to_owned).collect();
            }
            name => self.login.take(name, value),
        }
        Ok(())
    }

    fn header(&mut self, text: &str) {
        if let Some(file) = text.strip_prefix('@') {
            self.notes.push(format!(
                "headers were not read from file {file}; add them yourself"
            ));
            return;
        }
        match text.split_once(':') {
            Some((name, value)) if value.trim().is_empty() => self.hide(name),
            // Old browsers also copy HTTP/2's `:authority: …`, which is not a header.
            Some(("", _)) => {}
            Some((name, value)) => self.headers.push(Field::new(name.trim(), value.trim())),
            None => {
                if let Some(name) = text.trim_end().strip_suffix(';') {
                    self.headers.push(Field::new(name, ""));
                }
            }
        }
    }

    /// `-H 'Accept:'` means do not send that header.
    fn hide(&mut self, name: &str) {
        self.settings
            .hidden_headers
            .push(name.trim().to_lowercase());
    }

    fn default_header(&mut self, name: &str, value: &str) {
        self.defaults.push(Field::new(name, value));
    }

    fn without_tls(&mut self, names: &[&str]) {
        for name in names {
            if !self.settings.disabled_tls.iter().any(|known| known == name) {
                self.settings.disabled_tls.push((*name).to_owned());
            }
        }
    }
}
