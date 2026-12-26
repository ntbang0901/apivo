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
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut events = vec![];
    let mut now = Event::default();
    let mut lines = 0;
    for line in lines_of(text) {
        if line.is_empty() {
            finish(&mut events, &mut now, &mut lines);
            continue;
        }
        let (field, value) = line.split_once(':').unwrap_or((line, ""));
        let value = value.strip_prefix(' ').unwrap_or(value);
        match field {
            "event" => now.kind = value.to_owned(),
            "data" => {
                if lines > 0 {
                    now.data.push('\n');
                }
                now.data.push_str(value);
                lines += 1;
            }
            "id" if !value.contains('\0') => now.id = value.to_owned(),
            "retry" => now.retry = value.parse().ok(),
            _ => {}
        }
    }
    if lines > 0 {
        now.cut = true;
        finish(&mut events, &mut now, &mut lines);
    }
    events
}

fn finish(events: &mut Vec<Event>, now: &mut Event, lines: &mut usize) {
    let id = now.id.clone();
    let mut event = std::mem::take(now);
    now.id = id;
    if std::mem::take(lines) == 0 {
        return;
    }
    if event.kind.is_empty() {
        event.kind = "message".into();
    }
    events.push(event);
}

/// Dòng kết thúc bằng `\r\n`, `\n` hoặc `\r`. Phần sau dấu xuống dòng cuối không phải là một dòng.
fn lines_of(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let end = rest.find(['\r', '\n']).unwrap_or(rest.len());
        let line = &rest[..end];
        rest = &rest[end..];
        rest = rest
            .strip_prefix("\r\n")
            .or_else(|| rest.strip_prefix(['\r', '\n']))
            .unwrap_or(rest);
        Some(line)
    })
}
