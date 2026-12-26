use super::lexer::{Kind, Lexer};

/// Có một chỗ nằm trong nhiều hơn `most` cặp ngoặc. Dùng để từ chối trước khi đưa cho thứ đọc bằng đệ
/// quy, vì tràn stack làm tắt cả app.
pub(crate) fn is_deeper_than(text: &str, most: usize) -> bool {
    let mut depth = 0usize;
    let mut bytes = text.bytes();
    while let Some(byte) = bytes.next() {
        match byte {
            b'"' => {
                while let Some(inner) = bytes.next() {
                    match inner {
                        b'\\' => drop(bytes.next()),
                        b'"' => break,
                        _ => {}
                    }
                }
            }
            b'[' | b'{' => {
                depth += 1;
                if depth > most {
                    return true;
                }
            }
            b']' | b'}' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    false
}

/// Có hơn một giá trị nối nhau, như trong NDJSON.
pub fn has_many(text: &str) -> bool {
    let mut lexer = Lexer::new(text);
    let mut depth = 0usize;
    let mut is_done = false;
    while let Ok(Some(token)) = lexer.next() {
        match token.kind {
            Kind::LineComment | Kind::BlockComment => continue,
            _ if is_done => return true,
            Kind::Open => depth += 1,
            Kind::Close => depth = depth.saturating_sub(1),
            _ => {}
        }
        is_done = depth == 0;
    }
    false
}
