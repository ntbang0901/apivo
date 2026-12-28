//! Decodes MsgPack into JSON for reading.

/// Data nested deeper than this is almost certainly corrupt.
const DEEPEST: usize = 500;
/// An object used as a key becomes a JSON string. A key inside a key doubles the escaping at each level, so
/// a few dozen bytes are enough to fill memory.
const DEEPEST_KEY: usize = 4;

/// Concatenated values, one per line. Raw bytes become `{"$bytes": "hex"}`, extension types become
/// `{"$type": number, "$bytes": "hex"}`, because JSON has no place for them.
pub fn to_json(bytes: &[u8]) -> Result<String, String> {
    let mut reader = Reader {
        bytes,
        at: 0,
        keys: 0,
        out: String::with_capacity(bytes.len() * 2),
    };
    while reader.at < bytes.len() {
        if reader.at > 0 {
            reader.out.push('\n');
        }
        reader.value(0)?;
    }
    Ok(reader.out)
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
    /// How many keys deep the reader is.
    keys: usize,
    out: String,
}

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], String> {
        let end = self.at.checked_add(count);
        let part = end.and_then(|end| self.bytes.get(self.at..end));
        let part =
            part.ok_or_else(|| format!("the MsgPack data is cut off at byte {}", self.at))?;
        self.at += count;
        Ok(part)
    }

    /// An unsigned integer of `width` bytes.
    fn unsigned(&mut self, width: usize) -> Result<u64, String> {
        let part = self.take(width)?;
        Ok(part.iter().fold(0, |sum, byte| sum << 8 | u64::from(*byte)))
    }

    fn signed(&mut self, width: usize) -> Result<i64, String> {
        let unused = 64 - 8 * width as u32;
        Ok((self.unsigned(width)? << unused) as i64 >> unused)
    }

    fn length(&mut self, width: usize) -> Result<usize, String> {
        Ok(self.unsigned(width)? as usize)
    }

    fn value(&mut self, depth: usize) -> Result<(), String> {
        if depth > DEEPEST {
            return Err("this MsgPack data is nested too deeply".into());
        }
        let start = self.at;
        let mark = self.take(1)?[0];
        match mark {
            0x00..=0x7f => self.out.push_str(&mark.to_string()),
            0xe0..=0xff => self.out.push_str(&(mark as i8).to_string()),
            0x80..=0x8f => self.map(usize::from(mark & 0x0f), depth)?,
            0x90..=0x9f => self.list(usize::from(mark & 0x0f), depth)?,
            0xa0..=0xbf => self.text(usize::from(mark & 0x1f))?,
            0xc0 => self.out.push_str("null"),
            0xc2 => self.out.push_str("false"),
            0xc3 => self.out.push_str("true"),
            0xc4..=0xc6 => {
                let length = self.length(1 << (mark - 0xc4))?;
                self.raw(length, None)?;
            }
            0xc7..=0xc9 => {
                let length = self.length(1 << (mark - 0xc7))?;
                let kind = self.signed(1)?;
                self.raw(length, Some(kind))?;
            }
            0xca => {
                let bits = self.unsigned(4)? as u32;
                self.number(
                    f32::from_bits(bits).to_string(),
                    f32::from_bits(bits).is_finite(),
                );
            }
            0xcb => {
                let value = f64::from_bits(self.unsigned(8)?);
                self.number(value.to_string(), value.is_finite());
            }
            0xcc..=0xcf => {
                let value = self.unsigned(1 << (mark - 0xcc))?;
                self.out.push_str(&value.to_string());
            }
            0xd0..=0xd3 => {
                let value = self.signed(1 << (mark - 0xd0))?;
                self.out.push_str(&value.to_string());
            }
            0xd4..=0xd8 => {
                let kind = self.signed(1)?;
                self.raw(1 << (mark - 0xd4), Some(kind))?;
            }
            0xd9..=0xdb => {
                let length = self.length(1 << (mark - 0xd9))?;
                self.text(length)?;
            }
            0xdc | 0xdd => {
                let length = self.length(2 << (mark - 0xdc))?;
                self.list(length, depth)?;
            }
            0xde | 0xdf => {
                let length = self.length(2 << (mark - 0xde))?;
                self.map(length, depth)?;
            }
            0xc1 => return Err(format!("byte {start} is not MsgPack")),
        }
        Ok(())
    }

    /// JSON cannot write infinity and NaN as numbers.
    fn number(&mut self, text: String, is_finite: bool) {
        if is_finite {
            self.out.push_str(&text);
        } else {
            self.quoted(&text);
        }
    }

    fn quoted(&mut self, text: &str) {
        self.out
            .push_str(&serde_json::Value::from(text).to_string());
    }

    fn text(&mut self, length: usize) -> Result<(), String> {
        let text = String::from_utf8_lossy(self.take(length)?);
        self.quoted(&text);
        Ok(())
    }

    fn raw(&mut self, length: usize, kind: Option<i64>) -> Result<(), String> {
        let hex: String = self
            .take(length)?
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        self.out.push('{');
        if let Some(kind) = kind {
            self.out.push_str(&format!("\"$type\":{kind},"));
        }
        self.out.push_str(&format!("\"$bytes\":\"{hex}\"}}"));
        Ok(())
    }

    fn list(&mut self, length: usize, depth: usize) -> Result<(), String> {
        self.out.push('[');
        for index in 0..length {
            if index > 0 {
                self.out.push(',');
            }
            self.value(depth + 1)?;
        }
        self.out.push(']');
        Ok(())
    }

    fn map(&mut self, length: usize, depth: usize) -> Result<(), String> {
        self.out.push('{');
        for index in 0..length {
            if index > 0 {
                self.out.push(',');
            }
            let start = self.out.len();
            if self.keys == DEEPEST_KEY {
                return Err("this MsgPack data has keys nested too deeply".into());
            }
            self.keys += 1;
            self.value(depth + 1)?;
            self.keys -= 1;
            // A MsgPack key may be a number or a whole object, while a JSON key must be a string.
            if self.out.as_bytes()[start] != b'"' {
                let key = self.out.split_off(start);
                self.quoted(&key);
            }
            self.out.push(':');
            self.value(depth + 1)?;
        }
        self.out.push('}');
        Ok(())
    }
}
