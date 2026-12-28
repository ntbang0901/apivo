//! CSV and TSV. Fields are split by hand because it matters whether an empty one is quoted: `,,` is `NULL`,
//! `,"",` is an empty string.

use std::{borrow::Cow, io::Read as _, path::Path};

use encoding_rs::{Encoding, UTF_8, WINDOWS_1258};
use icu_normalizer::ComposingNormalizerBorrowed;
use s1post_store::{CsvOptions, ReadOptions};

use super::{Names, Summary, Watch, extension, failed, open, room};
use crate::{Cell, Column, Sink, Trouble};

const CHUNK: usize = 1 << 16;
/// Leading rows used to guess the delimiter.
const SAMPLE_LINES: usize = 50;

pub(super) fn read(
    path: &Path,
    options: &ReadOptions,
    sink: &mut dyn Sink,
    watch: &mut Watch<'_>,
) -> Result<Summary, Trouble> {
    let given = options.csv.clone().unwrap_or_default();
    let encoding = match &given.encoding {
        Some(name) => Encoding::for_label(name.trim().as_bytes())
            .ok_or_else(|| Trouble::file(format!("unknown encoding {name}")))?,
        None => guess_encoding(path, watch)?,
    };
    let delimiter = match given.delimiter.as_deref() {
        Some("\\t") => '\t',
        Some(text) => {
            let mut chars = text.chars();
            match (chars.next(), chars.next()) {
                (Some(one), None) if !matches!(one, '"' | '\r' | '\n') => one,
                _ => return Err(Trouble::file("the delimiter must be a single character")),
            }
        }
        None => guess_delimiter(path, encoding)?,
    };
    let header = given.header.unwrap_or(true);
    let mut rows = Rows {
        sink,
        header,
        names: Names::default(),
        width: 0,
        first_width: 0,
        compose: encoding == WINDOWS_1258,
        ragged: 0,
    };
    split(path, encoding, delimiter, watch, &mut |fields| {
        rows.take(fields)
    })?;
    let ragged = rows.ragged;
    Ok(Summary {
        ragged,
        used: ReadOptions {
            csv: Some(CsvOptions {
                delimiter: Some(if delimiter == '\t' {
                    "\\t".into()
                } else {
                    delimiter.into()
                }),
                encoding: Some(encoding.name().to_lowercase()),
                header: Some(header),
            }),
            ..ReadOptions::default()
        },
        sheets: vec![],
    })
}

struct Rows<'a> {
    sink: &'a mut dyn Sink,
    /// The first row holds the column names and has not been read yet.
    header: bool,
    names: Names,
    width: usize,
    first_width: usize,
    compose: bool,
    ragged: u64,
}

impl Rows<'_> {
    fn take(&mut self, fields: Vec<(String, bool)>) -> Result<bool, Trouble> {
        let compose = self.compose;
        // windows-1258 writes tone marks as separate characters; composing them lets searches match.
        let tidy = |text: String| {
            if !compose {
                return text;
            }
            match ComposingNormalizerBorrowed::new_nfc().normalize(&text) {
                Cow::Owned(composed) => composed,
                Cow::Borrowed(_) => text,
            }
        };
        if self.header {
            self.header = false;
            for (name, _) in fields {
                self.add(&tidy(name))?;
            }
            self.first_width = self.width;
            return Ok(true);
        }
        if self.first_width == 0 {
            self.first_width = fields.len();
        }
        if fields.len() != self.first_width {
            self.ragged += 1;
        }
        while self.width < fields.len() {
            self.add("")?;
        }
        let cells = fields.into_iter().map(|(text, quoted)| {
            if text.is_empty() && !quoted {
                Cell::Null
            } else {
                Cell::Text(tidy(text))
            }
        });
        self.sink.row(cells.collect())
    }

    fn add(&mut self, name: &str) -> Result<(), Trouble> {
        room(self.width)?;
        let name = self.names.take(name, self.width);
        self.width += 1;
        self.sink.column(Column {
            name,
            kind: String::new(),
        })
    }
}

/// BOM, then UTF-8 if the whole file is valid UTF-8, otherwise the Windows Vietnamese code page.
fn guess_encoding(path: &Path, watch: &Watch<'_>) -> Result<&'static Encoding, Trouble> {
    let mut file = open(path)?;
    let mut buffer = vec![0; CHUNK];
    let mut kept = 0;
    let mut first = true;
    loop {
        watch.check()?;
        let count = file
            .read(&mut buffer[kept..])
            .map_err(|error| failed(path, error))?;
        let filled = kept + count;
        if first && let Some((encoding, _)) = Encoding::for_bom(&buffer[..filled]) {
            return Ok(encoding);
        }
        first = false;
        if let Err(error) = std::str::from_utf8(&buffer[..filled]) {
            // A character cut at the end of a chunk waits for the rest.
            if error.error_len().is_some() || count == 0 {
                return Ok(WINDOWS_1258);
            }
            buffer.copy_within(error.valid_up_to()..filled, 0);
            kept = filled - error.valid_up_to();
            continue;
        }
        kept = 0;
        if count == 0 {
            return Ok(UTF_8);
        }
    }
}

fn guess_delimiter(path: &Path, encoding: &'static Encoding) -> Result<char, Trouble> {
    if extension(path) == "tsv" {
        return Ok('\t');
    }
    let mut head = vec![];
    open(path)?
        .take(CHUNK as u64)
        .read_to_end(&mut head)
        .map_err(|error| failed(path, error))?;
    let text = encoding.decode(&head).0;
    let counts = |wanted: char| {
        let mut lines = vec![0_usize];
        let mut quoted = false;
        for one in text.chars() {
            match one {
                '"' => quoted = !quoted,
                '\n' if !quoted => {
                    if lines.len() == SAMPLE_LINES {
                        break;
                    }
                    lines.push(0);
                }
                one if one == wanted && !quoted => {
                    if let Some(last) = lines.last_mut() {
                        *last += 1;
                    }
                }
                _ => {}
            }
        }
        lines
    };
    // The right delimiter gives the same field count on the most rows.
    let score = |wanted: char| {
        let lines = counts(wanted);
        let first = lines.first().copied().unwrap_or_default();
        let same = lines
            .iter()
            .filter(|count| **count == first && first > 0)
            .count();
        (same, first)
    };
    let best = [';', '\t', '|', ',']
        .into_iter()
        .map(|one| (score(one), one))
        .max_by_key(|(score, _)| *score);
    Ok(match best {
        Some(((same, _), one)) if same > 0 => one,
        _ => ',',
    })
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Start,
    Plain,
    Quoted,
    /// Just met a quote inside a quoted field.
    Closing,
}

/// Each field with whether it was quoted.
type Record = Vec<(String, bool)>;

struct Splitter {
    delimiter: char,
    state: State,
    field: String,
    quoted: bool,
    record: Record,
    /// A Windows line break is two characters.
    after_return: bool,
}

impl Splitter {
    fn end_field(&mut self) {
        self.record
            .push((std::mem::take(&mut self.field), self.quoted));
        self.quoted = false;
        self.state = State::Start;
    }

    /// Skip fully blank lines.
    fn end_record(&mut self) -> Option<Record> {
        if self.record.is_empty() && self.field.is_empty() && !self.quoted {
            return None;
        }
        self.end_field();
        Some(std::mem::take(&mut self.record))
    }

    fn feed(&mut self, one: char) -> Option<Record> {
        let after_return = std::mem::replace(&mut self.after_return, false);
        if self.state == State::Quoted {
            if one == '"' {
                self.state = State::Closing;
            } else {
                self.field.push(one);
            }
            return None;
        }
        match one {
            '\n' if after_return => None,
            '\r' | '\n' => {
                self.after_return = one == '\r';
                self.end_record()
            }
            '"' if self.state == State::Start => {
                self.state = State::Quoted;
                self.quoted = true;
                None
            }
            '"' if self.state == State::Closing => {
                self.field.push('"');
                self.state = State::Quoted;
                None
            }
            one if one == self.delimiter => {
                self.end_field();
                None
            }
            one => {
                self.field.push(one);
                self.state = State::Plain;
                None
            }
        }
    }
}

fn split(
    path: &Path,
    encoding: &'static Encoding,
    delimiter: char,
    watch: &mut Watch<'_>,
    take: &mut dyn FnMut(Record) -> Result<bool, Trouble>,
) -> Result<(), Trouble> {
    let mut file = open(path)?;
    let total = file.metadata().map_err(|error| failed(path, error))?.len();
    let mut decoder = encoding.new_decoder();
    let mut bytes = vec![0; CHUNK];
    let mut text = String::with_capacity(CHUNK * 4);
    let mut splitter = Splitter {
        delimiter,
        state: State::Start,
        field: String::new(),
        quoted: false,
        record: vec![],
        after_return: false,
    };
    let mut done = 0;
    loop {
        watch.check()?;
        let count = file.read(&mut bytes).map_err(|error| failed(path, error))?;
        text.clear();
        // The buffer fits the longest decoding, so one call consumes the whole chunk.
        let _ = decoder.decode_to_string(&bytes[..count], &mut text, count == 0);
        for one in text.chars() {
            if let Some(record) = splitter.feed(one)
                && !take(record)?
            {
                return Ok(());
            }
        }
        done += count as u64;
        (watch.progress)(done, total);
        if count == 0 {
            break;
        }
    }
    if splitter.state == State::Quoted {
        return Err(Trouble::file(
            "a quote is opened and never closed; the CSV file is truncated or malformed",
        ));
    }
    if let Some(record) = splitter.end_record() {
        take(record)?;
    }
    Ok(())
}
