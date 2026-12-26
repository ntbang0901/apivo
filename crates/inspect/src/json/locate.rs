use super::{
    lexer::{Kind, Lexer},
    unquote,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Segment {
    Name(String),
    Index(usize),
}

/// Giá trị nằm ở một chỗ trong JSON.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Located {
    pub path: Vec<Segment>,
    /// Đoạn chữ của giá trị, tính bằng byte.
    pub from: usize,
    pub to: usize,
}

struct Level {
    start: usize,
    is_list: bool,
    index: usize,
    /// Tên của trường đang đọc, còn nguyên dấu nháy.
    key: Option<(usize, usize)>,
    after_colon: bool,
}

/// Giá trị ở byte thứ `at`. Đứng trên tên của trường là chỉ giá trị của trường đó, đứng trên dấu
/// ngoặc hay khoảng trắng là chỉ cả phần bao quanh. `None` khi chỗ đó nằm ngoài mọi giá trị. Chỉ
/// dùng cho chữ đã biết là JSON; chữ khác vẫn có thể nhận được một câu trả lời, nhưng vô nghĩa.
pub fn locate(text: &str, at: usize) -> Option<Located> {
    let mut lexer = Lexer::new(text);
    let mut levels: Vec<Level> = vec![];
    // Đứng ở khóa thì đợi tới giá trị của nó rồi mới trả lời.
    let mut on_key = false;
    while let Some(token) = lexer.next().ok()? {
        let end = token.at + token.text.len();
        if token.at > at && !on_key {
            return enclosing(text, lexer, &levels);
        }
        match token.kind {
            Kind::LineComment | Kind::BlockComment => {}
            Kind::Comma => {
                if let Some(level) = levels.last_mut() {
                    level.index += 1;
                    level.key = None;
                    level.after_colon = false;
                }
            }
            Kind::Colon => levels.last_mut()?.after_colon = true,
            Kind::Open => {
                levels.push(Level {
                    start: token.at,
                    is_list: token.text == "[",
                    index: 0,
                    key: None,
                    after_colon: false,
                });
                if at < end || on_key {
                    return enclosing(text, lexer, &levels);
                }
            }
            Kind::Close => {
                let closed = levels.last()?.start;
                if at < end {
                    let path = path_of(text, &levels[..levels.len() - 1]);
                    return Some(Located {
                        path,
                        from: closed,
                        to: end,
                    });
                }
                levels.pop();
            }
            Kind::Scalar => {
                let is_key = levels
                    .last()
                    .is_some_and(|level| !level.is_list && !level.after_colon);
                // Con trỏ đứng ngay sau chữ cuối vẫn là đang chỉ vào nó.
                let is_here = at <= end || on_key;
                if is_key {
                    levels.last_mut()?.key = Some((token.at, end));
                    on_key = is_here;
                } else if is_here {
                    return Some(Located {
                        path: path_of(text, &levels),
                        from: token.at,
                        to: end,
                    });
                }
            }
        }
    }
    None
}

/// Phần bao quanh, đọc tiếp tới dấu ngoặc đóng của nó.
fn enclosing(text: &str, mut lexer: Lexer<'_>, levels: &[Level]) -> Option<Located> {
    let (level, outer) = levels.split_last()?;
    // Mẩu vừa đọc có thể đã mở hay đóng một cặp ngoặc, nên đọc lại từ chỗ mở cho chắc.
    lexer.rewind(level.start);
    let mut depth = 0usize;
    while let Some(token) = lexer.next().ok()? {
        match token.kind {
            Kind::Open => depth += 1,
            Kind::Close => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return Some(Located {
                path: path_of(text, outer),
                from: level.start,
                to: token.at + 1,
            });
        }
    }
    None
}

fn path_of(text: &str, levels: &[Level]) -> Vec<Segment> {
    let segment = |level: &Level| match level.key {
        _ if level.is_list => Segment::Index(level.index),
        Some((from, to)) => {
            let raw = &text[from..to];
            Segment::Name(unquote(raw).map_or_else(|| raw.to_owned(), Into::into))
        }
        None => Segment::Name(String::new()),
    };
    levels.iter().map(segment).collect()
}
