//! Assemble the gathered parts into a request.

use percent_encoding::percent_decode_str;
use s1post_store::{BodyDoc, BodyKind, Field, RequestDoc, SendSettings};

use super::Draft;
use crate::{
    Unreadable,
    curl::{
        address::{self, Address},
        body::{self, Piece, TypeHeader},
    },
};

/// The app drops the body for these methods unless told to keep it.
const USUALLY_WITHOUT_BODY: [&str; 5] = ["GET", "HEAD", "COPY", "PURGE", "UNLOCK"];

impl Draft {
    pub(super) fn finish(&mut self) -> Result<Vec<RequestDoc>, Unreadable> {
        let mut urls = std::mem::take(&mut self.urls);
        urls.retain(|url| !url.trim().is_empty());
        if urls.is_empty() {
            return Err(Unreadable::new("the curl command has no URL"));
        }
        // A sentence starting with the word "curl" is not a command.
        if urls.len() > 1 && !urls.iter().any(|url| address::looks_like_address(url)) {
            return Err(Unreadable::new("no URL found in the curl command"));
        }
        for field in std::mem::take(&mut self.defaults) {
            if !self.has_header(&field.name) {
                self.headers.push(field);
            }
        }
        let cookies = std::mem::take(&mut self.cookies);
        if !cookies.is_empty() && !self.has_header("cookie") {
            self.headers.push(Field::new("Cookie", cookies.join("; ")));
        }
        // The app computes the length; keeping the old number would send it wrong after editing the body.
        self.headers
            .retain(|field| !field.name.eq_ignore_ascii_case("content-length"));
        let data = std::mem::take(&mut self.data);
        let mut query = std::mem::take(&mut self.query);
        let mut body = BodyDoc::default();
        let has_data = !data.is_empty() && !self.get;
        if self.get {
            for piece in &data {
                if let Piece::File(path) = piece {
                    self.notes.push(format!(
                        "could not put the content of file {path} into the URL; add it to params \
                         yourself"
                    ));
                }
            }
            query.extend(data);
        } else if !self.parts.is_empty() {
            self.multipart(&mut body);
        } else if has_data {
            body = self.body(&data);
        }
        let query = body::as_query(&query);
        let mut requests = vec![];
        for url in urls {
            requests.push(self.request(&url, &query, body.clone(), has_data)?);
        }
        Ok(requests)
    }

    fn has_header(&self, name: &str) -> bool {
        self.headers
            .iter()
            .any(|field| field.name.eq_ignore_ascii_case(name))
    }

    fn drop_header(&mut self, name: &str) {
        self.headers
            .retain(|field| !field.name.eq_ignore_ascii_case(name));
    }

    fn body(&mut self, data: &[Piece]) -> BodyDoc {
        let mut types = self
            .headers
            .iter()
            .filter(|field| field.name.eq_ignore_ascii_case("content-type"));
        let typed = types.next().and_then(|field| field.value.clone());
        let hidden = self.hides("content-type");
        let (body, header) = body::from_data(data, typed.as_deref(), hidden, &mut self.notes);
        match header {
            TypeHeader::Keep => {}
            TypeHeader::Drop => self.drop_header("content-type"),
            TypeHeader::Add(value) => self.headers.push(Field::new("Content-Type", value)),
        }
        if body.kind == BodyKind::File {
            self.explain_path(&body.file);
        }
        body
    }

    fn hides(&self, name: &str) -> bool {
        self.settings.hidden_headers.iter().any(|one| one == name)
    }

    fn multipart(&mut self, body: &mut BodyDoc) {
        for path in self
            .parts
            .iter()
            .flat_map(|part| part.files.clone())
            .collect::<Vec<_>>()
        {
            self.explain_path(&path);
        }
        // The app sets this header together with the part boundary.
        self.drop_header("content-type");
        body.kind = BodyKind::Multipart;
        body.parts = std::mem::take(&mut self.parts);
    }

    fn request(
        &mut self,
        url: &str,
        query: &str,
        mut body: BodyDoc,
        has_data: bool,
    ) -> Result<RequestDoc, Unreadable> {
        let mut url = url.to_owned();
        if !self.globoff {
            let (plain, is_pattern) = address::unglobbed(&url);
            url = plain;
            if is_pattern {
                self.notes.push(
                    "the URL has a pattern such as [1-3] or {a,b}; curl sends several requests, \
                     but here the text is kept as is"
                        .into(),
                );
            }
        }
        let mut settings = self.settings.clone();
        if let Some(file) = &self.upload.clone() {
            url = self.upload(file, url, &mut body, &mut settings);
        }
        let Address {
            url,
            params,
            path_params,
            host,
            login,
        } = address::read(&url, query)?;
        let mut headers = self.headers.clone();
        let auth = self.login.auth(&mut headers, login, &host, &mut self.notes);
        let usual = match () {
            () if self.head => "HEAD",
            () if self.upload.is_some() => "PUT",
            () if has_data || body.kind != BodyKind::None => "POST",
            () => "GET",
        };
        let method = self.method.clone().unwrap_or_else(|| usual.into());
        if body.kind != BodyKind::None && USUALLY_WITHOUT_BODY.contains(&method.as_str()) {
            settings.always_send_body = Some(true);
        }
        Ok(RequestDoc {
            name: name_for(&url, &host),
            method,
            url,
            params,
            path_params,
            headers,
            auth,
            body,
            settings,
            ..RequestDoc::default()
        })
    }

    /// `-T file`. Returns the address, with the file name added when the address is a folder.
    fn upload(
        &mut self,
        file: &str,
        url: String,
        body: &mut BodyDoc,
        settings: &mut SendSettings,
    ) -> String {
        if file == "-" || file == "." {
            let note = "the uploaded content comes from the output of another command; pick a file";
            self.notes.push(note.into());
            return url;
        }
        self.explain_path(file);
        body.kind = BodyKind::File;
        body.file = file.to_owned();
        // curl does not guess a file's type. A pre-signed upload address rejects unexpected headers.
        if !self.has_header("content-type") && !self.hides("content-type") {
            settings.hidden_headers.push("content-type".into());
        }
        let name = file.rsplit(['/', '\\']).next().unwrap_or(file);
        let has_path = url
            .split_once("://")
            .map_or(url.as_str(), |(_, rest)| rest)
            .contains('/');
        if url.ends_with('/') {
            url + name
        } else if has_path || url.contains('?') {
            url
        } else {
            format!("{url}/{name}")
        }
    }
}

/// The path is what helps recognise a request; an address without a path uses the host name.
fn name_for(url: &str, host: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let path = rest
        .find('/')
        .map_or("", |at| &rest[at..])
        .trim_end_matches('/');
    match path {
        "" => host.to_owned(),
        path => percent_decode_str(path).decode_utf8_lossy().into_owned(),
    }
}
