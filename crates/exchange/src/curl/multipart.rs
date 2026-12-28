use s1post_store::{BodyDoc, BodyKind, PartDoc, PartKind};

/// DevTools copies a multipart form as one raw block. Split it back into parts so it can be edited.
/// `None` when the block does not follow the format.
pub(super) fn read(text: &str, content_type: &str, notes: &mut Vec<String>) -> Option<BodyDoc> {
    let boundary = content_type.split_once("boundary=")?.1;
    let boundary = boundary.split(';').next()?.trim().trim_matches('"');
    let mark = format!("--{boundary}");
    // Copied through cmd a line break is only one character. Line breaks inside values are kept.
    let line_end = if text.contains(&format!("{mark}\r\n")) {
        "\r\n"
    } else {
        "\n"
    };
    let mut pieces = text.split(mark.as_str());
    if !pieces.next()?.trim().is_empty() {
        return None;
    }
    let mut parts = vec![];
    for piece in pieces {
        if piece.starts_with("--") {
            break;
        }
        parts.push(part(piece.strip_prefix(line_end)?, line_end, notes)?);
    }
    (!parts.is_empty()).then(|| BodyDoc {
        kind: BodyKind::Multipart,
        parts,
        ..BodyDoc::default()
    })
}

fn part(text: &str, line_end: &str, notes: &mut Vec<String>) -> Option<PartDoc> {
    let (head, content) = text.split_once(&line_end.repeat(2))?;
    let header = |wanted: &str| {
        let mut lines = head.lines().filter_map(|line| line.split_once(':'));
        let (_, value) = lines.find(|(name, _)| name.trim().eq_ignore_ascii_case(wanted))?;
        Some(value.trim().to_owned())
    };
    let place = header("content-disposition")?;
    let quoted = |name: &str| {
        let value = place.split_once(&format!("; {name}=\""))?.1;
        Some(value.split('"').next()?.replace("%22", "\""))
    };
    let mut part = PartDoc {
        name: quoted("name")?,
        content_type: header("content-type").unwrap_or_default(),
        ..PartDoc::default()
    };
    match quoted("filename") {
        None => part.value = content.strip_suffix(line_end).unwrap_or(content).to_owned(),
        Some(file) => {
            part.kind = PartKind::File;
            if !file.is_empty() {
                notes.push(format!(
                    "pick file {file} again for part \"{}\", because the command does not include \
                     the file",
                    part.name
                ));
            }
            part.file_name = file;
        }
    }
    Some(part)
}
