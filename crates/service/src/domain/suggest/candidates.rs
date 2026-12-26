//! Gộp và xếp hạng các địa chỉ tìm được.

use std::{
    cmp::Reverse,
    collections::{HashMap, hash_map::Entry as Slot},
};

use s1post_local::{SentAddress, now};
use s1post_runner::Redactor;

use super::{
    Saved, UrlSource, UrlSuggestion,
    address::{fills, readable, without_login, without_scheme},
};

const DAY: i64 = 24 * 60 * 60 * 1000;

struct Candidate {
    suggestion: UrlSuggestion,
    at: i64,
    times: u32,
}

pub(super) struct Candidates<'a> {
    wanted: &'a str,
    redactor: Redactor,
    known: HashMap<(String, String), Candidate>,
    /// Khóa của request đã lưu trong `known`, theo ID.
    by_item: HashMap<String, (String, String)>,
}

impl<'a> Candidates<'a> {
    pub(super) fn new(wanted: &'a str) -> Self {
        Self {
            wanted,
            redactor: Redactor::new(),
            known: HashMap::new(),
            by_item: HashMap::new(),
        }
    }

    /// Địa chỉ để hiện. `None` khi chỗ khớp nằm trong phần bị che, vì hiện ra thì không ai hiểu vì
    /// sao có dòng đó.
    fn shown(&self, url: &str) -> Option<String> {
        let shown = readable(&without_login(&self.redactor.url(url)));
        shown.to_lowercase().contains(self.wanted).then_some(shown)
    }

    pub(super) fn add_saved(&mut self, saved: Saved) {
        let Some(url) = self.shown(&saved.url) else {
            return;
        };
        let key = (saved.method.clone(), url.clone());
        self.by_item.insert(saved.id.clone(), key.clone());
        self.known.entry(key).or_insert_with(|| Candidate {
            suggestion: UrlSuggestion {
                method: saved.method,
                url,
                source: UrlSource::Item {
                    id: saved.id,
                    path: saved.path,
                },
            },
            at: 0,
            times: 0,
        });
    }

    pub(super) fn add_sent(&mut self, sent: SentAddress) {
        let saved = sent.item.as_ref().and_then(|id| self.by_item.get(id));
        if let Some(candidate) = saved.and_then(|key| self.known.get_mut(key)) {
            candidate.used(&sent);
            // Cùng một request, chỉ khác là biến đã được thay, thì hiện một dòng là đủ.
            if fills(
                &candidate.suggestion.url,
                &readable(&without_login(&sent.url)),
            ) {
                return;
            }
        }
        let Some(url) = self.shown(&sent.url) else {
            return;
        };
        match self.known.entry((sent.method.clone(), url.clone())) {
            Slot::Occupied(mut slot) => slot.get_mut().used(&sent),
            Slot::Vacant(slot) => {
                slot.insert(Candidate {
                    suggestion: UrlSuggestion {
                        method: sent.method,
                        url,
                        source: UrlSource::History {
                            id: sent.last,
                            at: sent.at,
                        },
                    },
                    at: sent.at,
                    times: sent.times,
                });
            }
        }
    }

    /// Khớp từ đầu tên máy, rồi mới dùng, rồi dùng nhiều.
    pub(super) fn best(self, limit: usize) -> Vec<UrlSuggestion> {
        let now = now();
        let mut all: Vec<_> = self.known.into_values().collect();
        all.sort_by_cached_key(|candidate| {
            let url = candidate.suggestion.url.to_lowercase();
            let age = match (now - candidate.at) / DAY {
                0 => 0,
                1..7 => 1,
                7..30 => 2,
                _ => 3,
            };
            (
                !without_scheme(&url).starts_with(self.wanted),
                age,
                Reverse(candidate.times),
                Reverse(candidate.at),
                url,
                candidate.suggestion.method.clone(),
            )
        });
        let best = all.into_iter().take(limit);
        best.map(|candidate| candidate.suggestion).collect()
    }
}

impl Candidate {
    fn used(&mut self, sent: &SentAddress) {
        self.times += sent.times;
        if sent.at <= self.at {
            return;
        }
        self.at = sent.at;
        if let UrlSource::History { id, at } = &mut self.suggestion.source {
            (*id, *at) = (sent.last, sent.at);
        }
    }
}
