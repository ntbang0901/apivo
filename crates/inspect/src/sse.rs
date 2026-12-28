//! Reads `text/event-stream` the way browsers do.

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Event {
    /// `message` when the server sets none.
    pub kind: String,
    /// Kept from the previous event when this one sets none.
    pub id: String,
    pub data: String,
    /// Milliseconds the server asks to wait before reconnecting.
    pub retry: Option<u64>,
    /// The connection closed before this event was complete; a browser would drop it.
    pub cut: bool,
}

pub fn parse(text: &str) -> Vec<Event> {
    let mut reader = Reader::default();
    reader.push(text);
    reader.finish();
    reader.events
}

/// Reads incrementally, for a stream still arriving.
#[derive(Debug, Default)]
pub struct Reader {
    events: Vec<Event>,
    now: Event,
    data_lines: usize,
    /// The line whose line break has not arrived.
    line: String,
    started: bool,
    /// The previous chunk ended with `\r`, so a `\n` opening the next one is not another line.
    after_return: bool,
}

impl Reader {
    /// The complete events.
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

    /// End of the stream. The unfinished event is kept and marked `cut`.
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
            assert_eq!(reader.events(), parse(text), "split at byte {cut}");
        }
        assert_eq!(parse(text).len(), 3);
    }
}
