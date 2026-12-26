use std::sync::Arc;

use s1post_runner::{Event, Listener, Reveal};

/// Bỏ qua những lượt hỏi mà server chỉ trả lời "chưa xong". Vài giây một lượt suốt nhiều phút thì che
/// hết những dòng đáng đọc của console.
pub(super) struct QuietPolls(pub Arc<dyn Listener>);

impl Listener for QuietPolls {
    fn reveal(&self, found: Reveal<'_>) {
        self.0.reveal(found);
    }

    fn on(&self, event: &Event) {
        if let Event::Traffic {
            result: Ok(exchange),
            ..
        } = event
        {
            let body = String::from_utf8_lossy(&exchange.response().body);
            if body.contains("authorization_pending") || body.contains("slow_down") {
                return;
            }
        }
        self.0.on(event);
    }
}
