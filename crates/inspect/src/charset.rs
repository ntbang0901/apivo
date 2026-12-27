//! Đọc byte thành chữ theo bộ mã mà server khai, hoặc theo dấu vết trong nội dung.

use encoding_rs::{Decoder, Encoding, UTF_8, UTF_16BE, UTF_16LE, WINDOWS_1258};

/// Vì sao chọn bộ mã này.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Header,
    /// Dấu ở đầu file.
    Mark,
    /// Lời khai trong HTML hoặc XML, hay dáng của UTF-16.
    Content,
    Default,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decoded {
    pub text: String,
    /// Có byte không hợp với bộ mã, đã thay bằng `�`.
    pub broken: bool,
}

/// Tên chuẩn của bộ mã, ví dụ `windows-1258`.
pub fn detect(content_type: &str, body: &[u8]) -> (&'static str, Source) {
    if let Some((encoding, _)) = Encoding::for_bom(body) {
        return (encoding.name(), Source::Mark);
    }
    if let Some(encoding) = after(content_type, "charset").and_then(known) {
        return (encoding.name(), Source::Header);
    }
    let head = String::from_utf8_lossy(&body[..body.len().min(2048)]).to_ascii_lowercase();
    // JSON có thể chứa một trang HTML bên trong chuỗi; lời khai trong đó không phải của cả nội dung.
    let start = head.trim_start();
    let declared = if start.starts_with("<?xml") {
        let end = head.find("?>").unwrap_or(head.len());
        after(&head[..end], "encoding")
    } else if start.starts_with('<') && head.contains("<meta") {
        after(&head, "charset")
    } else {
        None
    };
    // Đã đọc được lời khai này thì nội dung không thể là UTF-16 như nó nói.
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

/// Giá trị đứng sau `name=`, bỏ dấu nháy.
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

/// Tên chuẩn, hoặc `None` khi không biết bộ mã này.
pub fn name(label: &str) -> Option<&'static str> {
    known(label).map(Encoding::name)
}

/// `None` khi không biết bộ mã này.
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

/// Đọc dần, cho nội dung còn đang về. Chữ nằm vắt qua hai đoạn vẫn ra đúng.
pub struct Reader {
    decoder: Decoder,
    /// Chữ cuối của windows-1258, dấu thanh của nó có thể nằm ở đoạn sau.
    held: String,
}

impl Reader {
    /// Không biết bộ mã thì đọc như UTF-8.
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
        // Một byte cho nhiều nhất ba byte UTF-8, cộng phần còn giữ từ lần trước.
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

/// Viết chữ ra byte sao cho người đọc theo `content_type` thấy đúng chữ đó. Bộ mã được khai không viết
/// được hết các chữ thì dùng UTF-8 có dấu ở đầu, vì dấu đó thắng mọi lời khai.
pub fn encode(text: &str, content_type: &str) -> Vec<u8> {
    let (declared, _) = detect(content_type, text.as_bytes());
    let encoding = known(declared).unwrap_or(UTF_8);
    match encoding.encode(text) {
        (bytes, used, false) if used == encoding => bytes.into_owned(),
        _ => [b"\xef\xbb\xbf", text.as_bytes()].concat(),
    }
}

/// Thứ tự: huyền, hỏi, ngã, sắc, nặng.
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

/// Windows-1258 viết dấu thanh thành một ký tự riêng đứng sau. Ghép lại thành một chữ, không thì tìm
/// "Việt" sẽ không thấy "Việt".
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
