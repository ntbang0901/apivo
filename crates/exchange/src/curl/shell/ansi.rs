use super::cursor::Cursor;

/// What is inside `$'…'`, after the opening mark. DevTools uses this form for text with quotes and control characters.
/// `None` when no closing mark is found.
pub(super) fn read(source: &mut Cursor) -> Option<String> {
    // `\x` is one byte, and several bytes make one non-ASCII character.
    let mut bytes: Vec<u8> = vec![];
    loop {
        let c = match source.next()? {
            '\'' => return Some(String::from_utf8_lossy(&bytes).into_owned()),
            '\\' => match source.next()? {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                'a' => '\x07',
                'b' => '\x08',
                'e' | 'E' => '\x1b',
                'f' => '\x0c',
                'v' => '\x0b',
                'x' => {
                    bytes.push(digits(source, 16, 2) as u8);
                    continue;
                }
                first @ '0'..='7' => {
                    let rest = digits_text(source, 8, 2);
                    let value = u32::from_str_radix(&format!("{first}{rest}"), 8);
                    bytes.push(value.unwrap_or_default() as u8);
                    continue;
                }
                'u' => unicode(source),
                'U' => char::from_u32(digits(source, 16, 8)).unwrap_or(char::REPLACEMENT_CHARACTER),
                other => other,
            },
            c => c,
        };
        bytes.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
    }
}

/// DevTools writes an emoji as two adjacent `\u` codes.
fn unicode(source: &mut Cursor) -> char {
    let first = digits(source, 16, 4) as u16;
    let mut units = vec![first];
    let mut ahead = source.clone();
    if (0xD800..0xDC00).contains(&first) && ahead.take("\\u") {
        units.push(digits(&mut ahead, 16, 4) as u16);
        *source = ahead;
    }
    let mut chars = char::decode_utf16(units);
    chars
        .next()
        .and_then(Result::ok)
        .unwrap_or(char::REPLACEMENT_CHARACTER)
}

fn digits(source: &mut Cursor, radix: u32, most: usize) -> u32 {
    u32::from_str_radix(&digits_text(source, radix, most), radix).unwrap_or_default()
}

fn digits_text(source: &mut Cursor, radix: u32, most: usize) -> String {
    let mut text = String::new();
    while text.len() < most
        && let Some(c) = source.peek().filter(|c| c.is_digit(radix))
    {
        text.push(c);
        source.next();
    }
    text
}
