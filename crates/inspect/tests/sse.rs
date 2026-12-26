use s1post_inspect::sse::{Event, parse};

fn event(kind: &str, id: &str, data: &str) -> Event {
    Event {
        kind: kind.into(),
        id: id.into(),
        data: data.into(),
        ..Event::default()
    }
}

#[test]
fn events_end_at_a_blank_line() {
    let text = "\u{feff}: chào\nretry: 3000\nevent: gia\nid: 7\ndata: {\"a\":1}\n\ndata:hai\r\ndata: dòng 🦗\r\n\r\nevent: trống\n\n";
    let mut first = event("gia", "7", "{\"a\":1}");
    first.retry = Some(3000);
    assert_eq!(parse(text), [first, event("message", "7", "hai\ndòng 🦗")]);
}

#[test]
fn an_unfinished_event_is_marked() {
    let events = parse("data: một\n\ndata: hai");
    assert_eq!(events.len(), 2);
    assert!(!events[0].cut);
    assert!(events[1].cut);
}

#[test]
fn odd_lines_are_harmless() {
    assert_eq!(parse(""), []);
    assert_eq!(parse("không có gì\n\n"), []);
    assert_eq!(parse("data\n\n"), [event("message", "", "")]);
    assert_eq!(
        parse("data: a\rdata: b\r\r"),
        [event("message", "", "a\nb")]
    );
    assert_eq!(parse("data:  x\n\n")[0].data, " x");
}
