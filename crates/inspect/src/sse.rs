//! Đọc `text/event-stream` theo cách của trình duyệt.

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Event {
    /// `message` khi server không đặt.
    pub kind: String,
    /// Giữ từ sự kiện trước nếu sự kiện này không đặt.
    pub id: String,
    pub data: String,
    /// Mili giây server xin chờ trước khi nối lại.
    pub retry: Option<u64>,
    /// Kết nối đóng khi sự kiện này chưa gửi xong; trình duyệt sẽ bỏ nó đi.
    pub cut: bool,
}

pub fn parse(text: &str) -> Vec<Event> {
    let mut reader = Reader::default();
    reader.push(text);
    reader.finish();
    reader.events
}

/// Đọc dần, cho luồng còn đang về.
#[derive(Debug, Default)]
pub struct Reader {
    events: Vec<Event>,
    now: Event,
    data_lines: usize,
    /// Dòng chưa thấy dấu xuống dòng.
    line: String,
    started: bool,
    /// Đoạn trước kết thúc bằng `\r`, nên `\n` đứng đầu đoạn sau không phải một dòng nữa.
    after_return: bool,
}

impl Reader {
    /// Những sự kiện đã trọn.
    pub fn events(&self) -> &[Event] {
        &self.events
    }

    pub fn push(&mut self, mut text: &str) {
        if text.is_empty() {
            return;
        }
        if !std::mem::replace(&mut self.started, true) {
            text = text.strip_prefix('\u{feff}').unwrap_or(text);
        }
        if std::mem::take(&mut self.after_return) {
            text = text.strip_prefix('\n').unwrap_or(text);
        }
        while let Some(end) = text.find(['\r', '\n']) {
            self.line.push_str(&text[..end]);
            let returned = text.as_bytes()[end] == b'\r';
            text = &text[end + 1..];
            if returned {
                match text.strip_prefix('\n') {
                    Some(rest) => text = rest,
                    None => self.after_return = text.is_empty(),
                }
            }
            self.take_line();
        }
        self.line.push_str(text);
    }

    /// Hết luồng. Sự kiện còn dở được giữ lại và đánh dấu `cut`.
    pub fn finish(&mut self) {
        if !self.line.is_empty() {
            self.take_line();
        }
        if self.data_lines > 0 {
            self.now.cut = true;
            self.end_event();
        }
    }

    fn take_line(&mut self) {
        let line = std::mem::take(&mut self.line);
        if line.is_empty() {
            self.end_event();
            return;
        }
        let (field, value) = line.split_once(':').unwrap_or((&line, ""));
        let value = value.strip_prefix(' ').unwrap_or(value);
        match field {
            "event" => self.now.kind = value.to_owned(),
            "data" => {
                if self.data_lines > 0 {
                    self.now.data.push('\n');
                }
                self.now.data.push_str(value);
                self.data_lines += 1;
            }
            "id" if !value.contains('\0') => self.now.id = value.to_owned(),
            "retry" => self.now.retry = value.parse().ok(),
            _ => {}
        }
    }

    fn end_event(&mut self) {
        let id = self.now.id.clone();
        let mut event = std::mem::take(&mut self.now);
        self.now.id = id;
        if std::mem::take(&mut self.data_lines) == 0 {
            return;
        }
        if event.kind.is_empty() {
            event.kind = "message".into();
        }
        self.events.push(event);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reading_piece_by_piece_gives_what_reading_at_once_gives() {
        let text =
            "\u{feff}event: a\r\ndata: một\r\n\r\nid: 7\rdata: hai\rdata: ba\r\rretry: 5\ndata: dở";
        for cut in (0..=text.len()).filter(|cut| text.is_char_boundary(*cut)) {
            let mut reader = Reader::default();
            reader.push(&text[..cut]);
            reader.push(&text[cut..]);
            reader.finish();
            assert_eq!(reader.events(), parse(text), "cắt ở byte {cut}");
        }
        assert_eq!(parse(text).len(), 3);
    }
}
