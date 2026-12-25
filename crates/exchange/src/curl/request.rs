//! Dựng request từ các cờ đã đọc.

use percent_encoding::percent_decode_str;
use s1post_store::{BodyDoc, BodyKind, Field, HttpChoice, PartDoc, RequestDoc, SendSettings};

use super::{
    address::{self, Address},
    auth::Login,
    body::{self, Piece, TypeHeader},
    flags::{self, Argument},
    form,
    shell::Input,
};
use crate::Unreadable;

/// App bỏ body của các method này, trừ khi được bảo giữ lại.
const USUALLY_WITHOUT_BODY: [&str; 5] = ["GET", "HEAD", "COPY", "PURGE", "UNLOCK"];

/// Một lệnh thành nhiều request khi có nhiều địa chỉ, hoặc có `--next`.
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
    /// Header từ các cờ riêng như `-A`. `-H` cùng tên luôn thắng, dù viết trước hay sau.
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
                "không đọc cookie từ file {value}; app dùng kho cookie của workspace"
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
            // `-1` là không giới hạn, app không có lựa chọn đó.
            "max-redirs" => settings.max_redirects = value.parse().ok(),
            "max-time" => match value.parse::<f64>() {
                Ok(seconds) => settings.timeout_ms = Some((seconds * 1000.0).round() as u32),
                Err(_) => {
                    return Err(Unreadable::new(format!(
                        "--max-time {value} không phải là số"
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
            self.notes
                .push(format!("không đọc header từ file {file}; hãy tự thêm vào"));
            return;
        }
        match text.split_once(':') {
            Some((name, value)) if value.trim().is_empty() => self.hide(name),
            // Trình duyệt cũ chép cả `:authority: …` của HTTP/2, thứ không phải header.
            Some(("", _)) => {}
            Some((name, value)) => self.headers.push(Field::new(name.trim(), value.trim())),
            None => {
                if let Some(name) = text.trim_end().strip_suffix(';') {
                    self.headers.push(Field::new(name, ""));
                }
            }
        }
    }

    /// `-H 'Accept:'` là đừng gửi header đó.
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

    /// Chữ, hoặc `@file`, hoặc `@-` là nội dung đưa vào từ ngoài.
    fn data_or_file(
        &mut self,
        value: &str,
        input: Option<&Input>,
        tidy: impl Fn(String) -> String,
    ) -> Option<Piece> {
        match (value.strip_prefix('@'), input) {
            (None, _) => Some(Piece::Raw(value.to_owned())),
            (Some("-"), Some(Input::Text(text))) => Some(Piece::Raw(tidy(text.clone()))),
            (Some("-"), Some(Input::File(path))) => Some(self.file(path)),
            (Some("-"), None) => {
                self.notes
                    .push("body lấy từ kết quả của lệnh khác; hãy tự điền vào".into());
                None
            }
            (Some(path), _) => Some(self.file(path)),
        }
    }

    fn file(&mut self, path: &str) -> Piece {
        self.explain_path(path);
        Piece::File(path.to_owned())
    }

    fn explain_path(&mut self, path: &str) {
        let is_absolute = path.starts_with('/') || path.get(1..3) == Some(":\\");
        if !is_absolute {
            self.notes.push(format!(
                "file {path} được tìm trong thư mục workspace; nếu nằm chỗ khác thì chọn lại"
            ));
        }
    }

    /// Giá trị của `--data-urlencode` và `--url-query`.
    fn plain(&mut self, text: &str) -> Option<Piece> {
        let Some(at) = text.find(['=', '@']) else {
            return Some(Piece::Plain {
                name: None,
                value: text.to_owned(),
            });
        };
        let (name, rest) = text.split_at(at);
        if let Some(file) = rest.strip_prefix('@') {
            self.notes
                .push(format!("không đọc giá trị từ file {file}; hãy tự điền vào"));
            return (!name.is_empty()).then(|| Piece::Plain {
                name: Some(name.to_owned()),
                value: String::new(),
            });
        }
        Some(Piece::Plain {
            name: Some(name.to_owned()).filter(|name| !name.is_empty()),
            value: rest[1..].to_owned(),
        })
    }

    fn finish(&mut self) -> Result<Vec<RequestDoc>, Unreadable> {
        let urls = std::mem::take(&mut self.urls);
        if urls.is_empty() {
            return Err(Unreadable::new("lệnh curl không có địa chỉ nào"));
        }
        // Câu văn mở đầu bằng chữ "curl" thì không phải là lệnh.
        if urls.len() > 1 && !urls.iter().any(|url| address::looks_like_address(url)) {
            return Err(Unreadable::new("không thấy địa chỉ nào trong lệnh curl"));
        }
        for field in std::mem::take(&mut self.defaults) {
            if !self.has_header(&field.name) {
                self.headers.push(field);
            }
        }
        if !self.cookies.is_empty() {
            let cookies = std::mem::take(&mut self.cookies);
            self.headers.push(Field::new("Cookie", cookies.join("; ")));
        }
        // Độ dài do app tự tính, giữ số cũ thì sửa body xong là gửi sai.
        self.headers
            .retain(|field| !field.name.eq_ignore_ascii_case("content-length"));
        let data = std::mem::take(&mut self.data);
        let mut query = std::mem::take(&mut self.query);
        let mut body = BodyDoc::default();
        let has_data = !data.is_empty() && !self.get;
        if self.get {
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
        // App tự đặt header này cùng chỗ ngăn cách các phần.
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
                    "địa chỉ có mẫu như [1-3] hay {a,b}; curl gửi nhiều lần, ở đây giữ nguyên chữ"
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

    /// `-T file`. Trả về địa chỉ, có thêm tên file khi địa chỉ là một thư mục.
    fn upload(
        &mut self,
        file: &str,
        url: String,
        body: &mut BodyDoc,
        settings: &mut SendSettings,
    ) -> String {
        if file == "-" || file == "." {
            let note = "nội dung gửi lên lấy từ kết quả của lệnh khác; hãy chọn một file";
            self.notes.push(note.into());
            return url;
        }
        self.explain_path(file);
        body.kind = BodyKind::File;
        body.file = file.to_owned();
        // curl không tự đoán kiểu của file. Địa chỉ tải lên đã ký sẵn từ chối header lạ.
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

/// Đường dẫn là phần giúp nhận ra request; địa chỉ không có đường dẫn thì dùng tên máy chủ.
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
