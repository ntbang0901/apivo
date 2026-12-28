//! Keys recognised by their own shape: a prefix, a whole-string pattern, a PEM block, a JWT.

use std::ops::Range;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};

use crate::{
    Candidate, Confidence, benign,
    rule::{JWT, PRIVATE_KEY},
    rules::{RULES, Rule, Set, Verdict},
};

/// Rules bucketed by the first byte of their prefix, so each position in the text only tries a few.
pub struct Index {
    by_first: Vec<Vec<(&'static str, &'static Rule)>>,
}

impl Index {
    pub fn new() -> Self {
        let mut by_first = vec![vec![]; 256];
        for rule in RULES {
            for prefix in rule.prefixes {
                if let Some(first) = prefix.bytes().next() {
                    by_first[usize::from(first)].push((*prefix, rule));
                }
            }
        }
        Self { by_first }
    }

    pub(crate) fn find(&self, text: &str, found: &mut Vec<Candidate>) {
        self.prefixed(text, found);
        tokens(text, found);
        private_keys(text, found);
        web_tokens(text, found);
    }

    fn prefixed(&self, text: &str, found: &mut Vec<Candidate>) {
        let bytes = text.as_bytes();
        for (at, byte) in bytes.iter().enumerate() {
            let rules = &self.by_first[usize::from(*byte)];
            if rules.is_empty() || !starts_word(bytes, at) {
                continue;
            }
            for (prefix, rule) in rules {
                if !bytes[at..].starts_with(prefix.as_bytes()) {
                    continue;
                }
                if let Some(one) = read_rule(text, at, prefix, rule) {
                    found.push(one);
                }
            }
        }
    }
}

/// Start of the string, or after a character that is not alphanumeric. A `\n` written in a JSON string is a break too.
fn starts_word(bytes: &[u8], at: usize) -> bool {
    let Some(before) = at.checked_sub(1).map(|at| bytes[at]) else {
        return true;
    };
    !before.is_ascii_alphanumeric() || at >= 2 && bytes[at - 2] == b'\\' && b"nrt".contains(&before)
}

fn run(bytes: &[u8], from: usize, set: Set) -> usize {
    let tail = bytes[from..].iter().take_while(|byte| set.holds(**byte));
    from + tail.count()
}

fn read_rule(text: &str, at: usize, prefix: &str, rule: &'static Rule) -> Option<Candidate> {
    let start = at + prefix.len();
    let mut end = run(text.as_bytes(), start, rule.set);
    // A sentence-ending dot is not part of the key.
    while end > start && text.as_bytes()[end - 1] == b'.' {
        end -= 1;
    }
    let body = &text[start..end];
    if !(rule.min..=rule.max).contains(&body.len()) || benign::is_benign(body) {
        return None;
    }
    let confidence = match rule.check.map_or(Verdict::Sure, |check| check(body)) {
        Verdict::Sure => Confidence::High,
        Verdict::Likely => Confidence::Medium,
        Verdict::No => return None,
    };
    let from = if rule.keeps_prefix { at } else { start };
    let mut one = Candidate::new(rule.id, confidence, from..end);
    one.label = rule.label.to_owned();
    Some(one)
}

/// Rule code, name and test on the whole string.
type Whole = (&'static str, &'static str, fn(&str) -> bool);

/// Kinds without a fixed prefix: the whole contiguous string has to be examined.
const WHOLE: [Whole; 7] = [
    ("telegram-bot", "Telegram bot token", telegram),
    ("discord-bot", "Discord bot token", discord),
    ("azure-ad-secret", "Azure client secret", azure_secret),
    ("azure-devops", "Azure DevOps token", azure_devops),
    ("terraform", "Terraform Cloud token", terraform),
    ("mailchimp", "Mailchimp API key", mailchimp),
    ("firebase-server", "Firebase server key", firebase),
];

/// Names of every key kind recognised without a custom pattern, in alphabetical order.
pub fn kinds() -> Vec<&'static str> {
    let prefixed = RULES.iter().map(|rule| rule.label);
    let whole = WHOLE.iter().map(|(_, label, _)| *label);
    let mut kinds: Vec<_> = prefixed.chain(whole).collect();
    kinds.sort_by_key(|kind| kind.to_lowercase());
    kinds.dedup();
    kinds
}

/// No pattern matches anything shorter than this.
const SHORTEST_WHOLE: usize = 35;

fn tokens(text: &str, found: &mut Vec<Candidate>) {
    let bytes = text.as_bytes();
    let joins = |byte: u8| byte.is_ascii_alphanumeric() || b"_.~:-".contains(&byte);
    let mut at = 0;
    while at < bytes.len() {
        let length = bytes[at..].iter().take_while(|byte| joins(**byte)).count();
        let end = at + length;
        if length >= SHORTEST_WHOLE {
            let mut range = at..at + text[at..end].trim_end_matches(['.', ':']).len();
            // Telegram's address writes `/bot<token>/`.
            if text[range.clone()].starts_with("bot") {
                range.start += 3;
            }
            found.extend(whole(&text[range.clone()], range));
        }
        at = end + 1;
    }
}

fn whole(token: &str, range: Range<usize>) -> Option<Candidate> {
    let (id, label, _) = WHOLE.iter().find(|(_, _, fits)| fits(token))?;
    if benign::is_benign(token) {
        return None;
    }
    let mut one = Candidate::new(id, Confidence::High, range);
    one.label = (*label).to_owned();
    Some(one)
}

fn all(part: &str, set: Set) -> bool {
    part.bytes().all(|byte| set.holds(byte))
}

fn digits(part: &str) -> bool {
    part.bytes().all(|byte| byte.is_ascii_digit())
}

fn telegram(token: &str) -> bool {
    token.split_once(':').is_some_and(|(bot, key)| {
        (8..=10).contains(&bot.len())
            && digits(bot)
            && key.len() == 35
            && key.starts_with("AA")
            && all(key, Set::Word)
    })
}

fn discord(token: &str) -> bool {
    let parts: Vec<&str> = token.split('.').collect();
    let [bot, stamp, sum] = parts[..] else {
        return false;
    };
    (24..=26).contains(&bot.len())
        && bot.starts_with(['M', 'N', 'O'])
        && stamp.len() == 6
        && (27..=38).contains(&sum.len())
        && parts.iter().all(|part| all(part, Set::Word))
}

fn azure_secret(token: &str) -> bool {
    (37..=40).contains(&token.len()) && token.get(3..6) == Some("8Q~")
}

fn azure_devops(token: &str) -> bool {
    token.len() == 84 && token.get(76..80) == Some("AZDO") && all(token, Set::Alnum)
}

fn terraform(token: &str) -> bool {
    token.split_once(".atlasv1.").is_some_and(|(id, key)| {
        id.len() == 14 && all(id, Set::Alnum) && key.len() >= 60 && all(key, Set::Word)
    })
}

fn mailchimp(token: &str) -> bool {
    token.split_once("-us").is_some_and(|(key, server)| {
        key.len() == 32 && all(key, Set::Hex) && (1..=2).contains(&server.len()) && digits(server)
    })
}

fn firebase(token: &str) -> bool {
    token.split_once(':').is_some_and(|(id, key)| {
        id.len() == 11 && id.starts_with("AAAA") && key.len() > 100 && key.starts_with("APA91b")
    })
}

const BEGIN: &str = "-----BEGIN ";
const DASHES: &str = "-----";
/// A block with fewer characters is an example.
const SHORTEST_KEY: usize = 40;

fn private_keys(text: &str, found: &mut Vec<Candidate>) {
    let mut from = 0;
    while let Some(at) = text[from..].find(BEGIN).map(|at| from + at) {
        let title = at + BEGIN.len();
        from = title;
        let Some(length) = text[title..].find(DASHES) else {
            return;
        };
        if !text[title..title + length].contains("PRIVATE KEY") {
            continue;
        }
        let body = title + length + DASHES.len();
        let close = text[body..].find("-----END ").map(|end| body + end);
        let inside = &text[body..close.unwrap_or(text.len())];
        let letters = inside
            .bytes()
            .filter(|byte| Set::Base64.holds(*byte))
            .count();
        if letters < SHORTEST_KEY || benign::is_benign(inside) {
            continue;
        }
        let end = close.map_or(text.len(), |close| {
            let after = close + "-----END ".len();
            let tail = text[after..].find(DASHES);
            tail.map_or(text.len(), |tail| after + tail + DASHES.len())
        });
        found.push(Candidate::new(PRIVATE_KEY, Confidence::High, at..end));
        from = end;
    }
}

/// Three base64 segments separated by dots, the first being JSON with `alg`.
fn web_tokens(text: &str, found: &mut Vec<Candidate>) {
    let bytes = text.as_bytes();
    let mut from = 0;
    while let Some(at) = text[from..].find("eyJ").map(|at| from + at) {
        let end = run(bytes, at, Set::Dotted);
        from = end;
        let token = text[at..end].trim_end_matches('.');
        if starts_word(bytes, at) && is_web_token(token) {
            found.push(Candidate::new(JWT, Confidence::High, at..at + token.len()));
        }
    }
}

fn is_web_token(token: &str) -> bool {
    let parts: Vec<&str> = token.split('.').collect();
    let [header, claims, signature] = parts[..] else {
        return false;
    };
    let is_signed = claims.len() > 8 && signature.len() >= 16;
    let names_algorithm = || {
        let decoded = URL_SAFE_NO_PAD.decode(header).ok()?;
        let header: serde_json::Value = serde_json::from_slice(&decoded).ok()?;
        header.get("alg").map(|_| ())
    };
    is_signed && names_algorithm().is_some()
}
