use std::sync::Arc;

use s1post_runner::{Event, Listener, Reveal};

/// Skips polls the server only answers "not yet". One every few seconds for minutes would bury the
/// console lines worth reading.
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
