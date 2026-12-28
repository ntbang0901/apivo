//! Reads bytes as text using the charset the server declares, or clues in the content.

use encoding_rs::{Decoder, Encoding, UTF_8, UTF_16BE, UTF_16LE, WINDOWS_1258};

/// Why this charset was chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Header,
    /// A byte order mark.
    Mark,
    /// A declaration in HTML or XML, or the shape of UTF-16.
    Content,
    Default,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decoded {
    pub text: String,
    /// Some bytes did not fit the charset and were replaced with `�`.
    pub broken: bool,
}

/// The standard name of a charset, such as `windows-1258`.
pub fn detect(content_type: &str, body: &[u8]) -> (&'static str, Source) {
    if let Some((encoding, _)) = Encoding::for_bom(body) {
        return (encoding.name(), Source::Mark);
    }
    if let Some(encoding) = after(content_type, "charset").and_then(known) {
        return (encoding.name(), Source::Header);
    }
    let head = String::from_utf8_lossy(&body[..body.len().min(2048)]).to_ascii_lowercase();
    // JSON may hold an HTML page inside a string; a declaration there is not about the whole content.
    let start = head.trim_start();
    let declared = if start.starts_with("<?xml") {
        let end = head.find("?>").unwrap_or(head.len());
        after(&head[..end], "encoding")
    } else if start.starts_with('<') && head.contains("<meta") {
        after(&head, "charset")
    } else {
        None
    };
    // If this declaration could be read, the content cannot be the UTF-16 it claims.
    if let Some(encoding) = declared
        .and_then(known)
        .filter(|it| it.is_ascii_compatible())
    {
        return (encoding.name(), Source::Content);
    }
    match body {
        [first, 0, second, 0, ..] if *first != 0 && *second != 0 => {
            (UTF_16LE.name(), Source::Content)
        }
        [0, first, 0, second, ..] if *first != 0 && *second != 0 => {
            (UTF_16BE.name(), Source::Content)
        }
        _ => (UTF_8.name(), Source::Default),
    }
}

/// The value after `name=`, without quotes.
fn after<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let start = text.to_ascii_lowercase().find(name)? + name.len();
    let value = text[start..].trim_start().strip_prefix('=')?.trim_start();
    let value = value.trim_start_matches(['"', '\'']);
    let end = value.find(|c: char| !c.is_ascii_alphanumeric() && !"-_:.".contains(c));
    Some(&value[..end.unwrap_or(value.len())])
}

fn known(label: &str) -> Option<&'static Encoding> {
    Encoding::for_label_no_replacement(label.as_bytes())
}

/// The standard name, or `None` for an unknown charset.
pub fn name(label: &str) -> Option<&'static str> {
    known(label).map(Encoding::name)
}

/// `None` for an unknown charset.
pub fn decode(body: &[u8], charset: &str) -> Option<Decoded> {
    let encoding = known(charset)?;
    let (text, broken) = encoding.decode_with_bom_removal(body);
    let text = if encoding == WINDOWS_1258 {
        compose(&text)
    } else {
        text.into_owned()
    };
    Some(Decoded { text, broken })
}

/// Reads incrementally, for content still arriving. Characters split across two chunks come out right.
pub struct Reader {
    decoder: Decoder,
    /// The last character of windows-1258, whose tone mark may be in the next chunk.
    held: String,
}

impl Reader {
    /// Unknown charsets are read as UTF-8.
    pub fn new(charset: &str) -> Self {
        let encoding = known(charset).unwrap_or(UTF_8);
        Self {
            decoder: encoding.new_decoder_with_bom_removal(),
            held: String::new(),
        }
    }

    pub fn push(&mut self, bytes: &[u8]) -> String {
        self.read(bytes, false)
    }

    pub fn finish(mut self) -> String {
        self.read(&[], true)
    }

    fn read(&mut self, bytes: &[u8], last: bool) -> String {
        let mut text = std::mem::take(&mut self.held);
        // One byte gives at most three UTF-8 bytes, plus what is held from last time.
        let room = self.decoder.max_utf8_buffer_length(bytes.len());
        text.reserve(room.unwrap_or(bytes.len()));
        let (_, _, _) = self.decoder.decode_to_string(bytes, &mut text, last);
        if self.decoder.encoding() != WINDOWS_1258 {
            return text;
        }
        let letter = text.chars().next_back();
        if let Some(letter) = letter.filter(|letter| !last && is_vowel(*letter)) {
            text.pop();
            self.held.push(letter);
        }
        compose(&text)
    }
}

fn is_vowel(letter: char) -> bool {
    VOWELS.iter().any(|(vowel, _)| *vowel == letter)
}

/// Writes text as bytes so that a reader of `content_type` sees exactly that text. When the declared charset
/// cannot express every character, UTF-8 with a byte order mark is used, since the mark beats any declaration.
pub fn encode(text: &str, content_type: &str) -> Vec<u8> {
    let (declared, _) = detect(content_type, text.as_bytes());
    let encoding = known(declared).unwrap_or(UTF_8);
    match encoding.encode(text) {
        (bytes, used, false) if used == encoding => bytes.into_owned(),
        _ => [b"\xef\xbb\xbf", text.as_bytes()].concat(),
    }
}

/// Order: grave, hook above, tilde, acute, dot below.
const TONES: [char; 5] = ['\u{300}', '\u{309}', '\u{303}', '\u{301}', '\u{323}'];
const VOWELS: [(char, &str); 24] = [
    ('a', "àảãáạ"),
    ('ă', "ằẳẵắặ"),
    ('â', "ầẩẫấậ"),
    ('e', "èẻẽéẹ"),
    ('ê', "ềểễếệ"),
    ('i', "ìỉĩíị"),
    ('o', "òỏõóọ"),
    ('ô', "ồổỗốộ"),
    ('ơ', "ờởỡớợ"),
    ('u', "ùủũúụ"),
    ('ư', "ừửữứự"),
    ('y', "ỳỷỹýỵ"),
    ('A', "ÀẢÃÁẠ"),
    ('Ă', "ẰẲẴẮẶ"),
    ('Â', "ẦẨẪẤẬ"),
    ('E', "ÈẺẼÉẸ"),
    ('Ê', "ỀỂỄẾỆ"),
    ('I', "ÌỈĨÍỊ"),
    ('O', "ÒỎÕÓỌ"),
    ('Ô', "ỒỔỖỐỘ"),
    ('Ơ', "ỜỞỠỚỢ"),
    ('U', "ÙỦŨÚỤ"),
    ('Ư', "ỪỬỮỨỰ"),
    ('Y', "ỲỶỸÝỴ"),
];

/// Windows-1258 writes tone marks as separate characters that follow. Compose them into one character, or
/// searching for "Việt" would not find "Việt".
fn compose(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(letter) = chars.next() {
        let whole = chars.peek().and_then(|next| {
            let tone = TONES.iter().position(|tone| tone == next)?;
            let (_, forms) = VOWELS.iter().find(|(vowel, _)| *vowel == letter)?;
            forms.chars().nth(tone)
        });
        if whole.is_some() {
            chars.next();
        }
        out.push(whole.unwrap_or(letter));
    }
    out
}
