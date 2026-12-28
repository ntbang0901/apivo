use std::{fmt::Write, path::Path};

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use s1post_core::Body;
use s1post_model::{FormContent, FormPart};

use crate::{
    content_type::content_type,
    files::{FileAccess, FileError, decode_base64},
};

/// Builds a `multipart/form-data` body. Files are referenced, not loaded into memory.
pub(crate) fn build(
    parts: &[FormPart],
    boundary: &str,
    files: &FileAccess,
    notes: &mut Vec<String>,
) -> Result<Body, FileError> {
    let mut form = Form {
        body: Body::empty(),
        boundary,
    };
    for part in parts.iter().filter(|part| !part.disabled) {
        let name = part.file_name.as_deref().map(base_name);
        match &part.content {
            FormContent::Text(text) => {
                let name = name.filter(|name| !name.is_empty());
                form.open(part, name, name);
                form.body.push_bytes(text.clone());
            }
            FormContent::Inline(text) => {
                form.open(part, name, name.or(Some("")));
                form.body.push_bytes(decode_base64(text).unwrap_or_else(|| {
                    notes.push(format!(
                        "the file field \"{}\" does not hold base64, so its text was sent as is",
                        part.key
                    ));
                    text.clone().into_bytes()
                }));
            }
            FormContent::Files(paths) => {
                // A path held in a variable may be empty when the user wants to attach nothing.
                let chosen: Vec<_> = paths.iter().filter(|path| !path.is_empty()).collect();
                if chosen.is_empty() {
                    notes.push(format!(
                        "no file is selected for \"{}\", so an empty file was sent",
                        part.key
                    ));
                    form.open(
                        part,
                        name.or(Some("")),
                        name.filter(|name| !name.is_empty()),
                    );
                }
                for (index, path) in chosen.into_iter().enumerate() {
                    if index > 0 {
                        form.close_part();
                    }
                    form.file(part, path, files)?;
                }
            }
        }
        form.close_part();
    }
    form.body.push_bytes(format!("--{boundary}--\r\n"));
    Ok(form.body)
}

struct Form<'a> {
    body: Body,
    boundary: &'a str,
}

impl Form<'_> {
    /// Without a `contentType` from the user, guesses from the name `guess_from`.
    fn open(&mut self, part: &FormPart, file_name: Option<&str>, guess_from: Option<&str>) {
        let mut head = format!(
            "--{}\r\nContent-Disposition: form-data; name=\"{}\"",
            self.boundary,
            quoted(&part.key)
        );
        if let Some(file_name) = file_name {
            let _ = write!(head, "; filename=\"{}\"", quoted(file_name));
            // Many servers read filename as latin-1, so accented names need this encoded form too.
            if !file_name.is_ascii() {
                let encoded = utf8_percent_encode(file_name, ATTR_CHAR);
                let _ = write!(head, "; filename*=UTF-8''{encoded}");
            }
        }
        let own = part.content_type.clone().filter(|kind| !kind.is_empty());
        let kind = own.or_else(|| guess_from.map(|name| content_type(Path::new(name))));
        if let Some(kind) = kind {
            let _ = write!(head, "\r\nContent-Type: {}", single_line(&kind));
        }
        head.push_str("\r\n\r\n");
        self.body.push_bytes(head);
    }

    fn file(&mut self, part: &FormPart, path: &str, files: &FileAccess) -> Result<(), FileError> {
        let real = files.resolve(path)?;
        let name = base_name(part.file_name.as_deref().unwrap_or(path));
        self.open(part, Some(name), Some(path));
        self.body
            .push_file(real)
            .map_err(|source| FileError::Unreadable {
                path: path.to_owned(),
                source,
            })
    }

    fn close_part(&mut self) {
        self.body.push_bytes("\r\n");
    }
}

/// What follows the last `/`.
fn base_name(path: &str) -> &str {
    let path = path.trim_end_matches('/');
    path.rsplit('/').next().unwrap_or(path)
}

/// Quotes and line breaks in a name would break the header, so they are escaped as browsers do.
fn quoted(text: &str) -> String {
    text.replace('"', "%22")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
}

fn single_line(text: &str) -> String {
    text.replace(['\r', '\n'], " ")
}

/// Characters RFC 5987 leaves unescaped.
const ATTR_CHAR: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'!')
    .remove(b'#')
    .remove(b'$')
    .remove(b'&')
    .remove(b'+')
    .remove(b'-')
    .remove(b'.')
    .remove(b'^')
    .remove(b'_')
    .remove(b'`')
    .remove(b'|')
    .remove(b'~');

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn part(key: &str, content: FormContent) -> FormPart {
        FormPart {
            key: key.to_owned(),
            content,
            content_type: None,
            file_name: None,
            disabled: false,
            extra: Default::default(),
        }
    }

    fn text(key: &str, value: &str) -> FormPart {
        part(key, FormContent::Text(value.to_owned()))
    }

    fn render(parts: &[FormPart], files: &FileAccess) -> String {
        let body = build(parts, "B", files, &mut vec![]).unwrap();
        String::from_utf8(body.read_all().unwrap().to_vec()).unwrap()
    }

    fn folder() -> (tempfile::TempDir, FileAccess) {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("up.txt"), "nội dung").unwrap();
        fs::write(dir.path().join("up.json"), "{}").unwrap();
        fs::write(dir.path().join("ảnh đẹp.PNG"), "zz").unwrap();
        let files = FileAccess::new(dir.path());
        (dir, files)
    }

    #[test]
    fn writes_text_fields_in_order_and_skips_disabled_ones() {
        let (_dir, files) = folder();
        let mut off = text("off", "1");
        off.disabled = true;
        let mut json = text("j", "{}");
        json.content_type = Some("application/json".to_owned());
        assert_eq!(
            render(&[text("t", "giá trị \"q\""), off, json], &files),
            "--B\r\nContent-Disposition: form-data; name=\"t\"\r\n\r\ngiá trị \"q\"\r\n\
             --B\r\nContent-Disposition: form-data; name=\"j\"\r\nContent-Type: application/json\r\n\r\n{}\r\n\
             --B--\r\n"
        );
    }

    #[test]
    fn repeats_the_field_for_every_file() {
        let (_dir, files) = folder();
        let many = FormContent::Files(vec!["up.txt".to_owned(), "up.json".to_owned()]);
        assert_eq!(
            render(&[part("f", many)], &files),
            "--B\r\nContent-Disposition: form-data; name=\"f\"; filename=\"up.txt\"\r\nContent-Type: text/plain\r\n\r\nnội dung\r\n\
             --B\r\nContent-Disposition: form-data; name=\"f\"; filename=\"up.json\"\r\nContent-Type: application/json\r\n\r\n{}\r\n\
             --B--\r\n"
        );
    }

    #[test]
    fn sends_an_empty_file_when_none_is_chosen() {
        let (_dir, files) = folder();
        assert_eq!(
            render(&[part("f", FormContent::Files(vec![]))], &files),
            "--B\r\nContent-Disposition: form-data; name=\"f\"; filename=\"\"\r\n\r\n\r\n--B--\r\n"
        );
    }

    #[test]
    fn encodes_names_that_would_break_the_header() {
        let (_dir, files) = folder();
        let mut named = part(
            "a\"b\r\nX: 1",
            FormContent::Files(vec!["ảnh đẹp.PNG".to_owned()]),
        );
        let body = render(&[named.clone()], &files);
        assert!(
            body.contains(
                "name=\"a%22b%0D%0AX: 1\"; filename=\"ảnh đẹp.PNG\"; \
                 filename*=UTF-8''%E1%BA%A3nh%20%C4%91%E1%BA%B9p.PNG\r\nContent-Type: image/png\r\n"
            ),
            "{body}"
        );
        named.file_name = Some("tên \"khác\".txt".to_owned());
        named.content_type = Some("text/x-y\r\nX: 1".to_owned());
        let body = render(&[named], &files);
        assert!(body.contains("filename=\"tên %22khác%22.txt\""), "{body}");
        assert!(body.contains("Content-Type: text/x-y  X: 1\r\n"), "{body}");
    }

    #[test]
    fn reports_a_missing_file() {
        let (_dir, files) = folder();
        let missing = part("f", FormContent::Files(vec!["không.có".to_owned()]));
        assert!(build(&[missing], "B", &files, &mut vec![]).is_err());
    }
}
