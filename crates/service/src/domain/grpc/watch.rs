//! Feeds the events of a running call into the tab's message log.

use std::sync::Arc;

use s1post_inspect::payload::PayloadKind;
use s1post_runner::{
    MASK,
    call::{Live, Signal},
};

use crate::{
    domain::request::recorder::Recorder,
    live::{Log, NewMessage, Side},
};

/// Feeds call events into the message log.
pub(super) struct Watch {
    pub log: Log,
    pub recorder: Arc<Recorder>,
}

impl Watch {
    fn status(&self, text: String, tags: Vec<(String, String)>) {
        let mut line = NewMessage::new(Side::Other, PayloadKind::Text, text);
        line.tags = tags;
        self.log.push(line);
    }
}

fn tags<'a>(headers: impl Iterator<Item = &'a s1post_core::Header>) -> Vec<(String, String)> {
    headers
        .map(|header| {
            let secret = header.name.eq_ignore_ascii_case("authorization");
            let value = if secret {
                MASK.to_owned()
            } else {
                header.value.clone()
            };
            (header.name.clone(), value)
        })
        .collect()
}

impl Live for Watch {
    fn on(&self, signal: Signal<'_>) {
        match signal {
            Signal::Opened {
                sent, connection, ..
            } => {
                self.log.protect(self.recorder.vaulted());
                let tls = connection.tls.as_ref().map_or_else(
                    || "no TLS".to_owned(),
                    |tls| tls.version.replace("TLSv", "TLS "),
                );
                self.status(format!("Connected, HTTP/2, {tls}"), tags(sent.iter()));
            }
            Signal::Answered { headers } => {
                self.status("The server sent metadata".into(), tags(headers.iter()));
            }
            Signal::Message { outgoing, text, .. } => {
                let side = if outgoing {
                    // A just substituted message may carry a value just taken from the vault.
                    self.log.protect(self.recorder.vaulted());
                    Side::Sent
                } else {
                    Side::Received
                };
                let data = text.to_owned();
                self.log
                    .push(NewMessage::new(side, PayloadKind::Json, data));
            }
            Signal::Notice(text) => self.status(text.to_owned(), vec![]),
        }
    }
}
