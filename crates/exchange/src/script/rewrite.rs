use std::ops::Range;

use super::{
    Dialect, Translated, lexer, modules,
    scope::Code,
    tables::{HELPERS, To},
};
use crate::foreign;

pub(super) fn rewrite(source: &str, dialect: Dialect) -> Translated {
    let code = Code::new(source, lexer::tokens(source));
    let mut writer = Writer {
        declared: code.declared(),
        code,
        dialect,
        left: vec![],
    };
    let body = writer.render(0..writer.code.tokens.len(), 0..source.len());
    writer.leave_imports();
    writer.left.extend(modules::missing(&writer.code));
    writer.left.sort_by_key(|(line, _)| *line);
    Translated {
        code: body,
        left: writer.left,
    }
}

/// Prepend to `code` the functions it calls. A name already in `source` belongs to the user.
pub(crate) fn with_helpers(source: &str, code: String) -> String {
    let mut out = String::new();
    for (name, helper) in HELPERS {
        if code.contains(&format!("{name}(")) && !source.contains(name) {
            out.push_str(helper);
            out.push('\n');
        }
    }
    out.push_str(&code);
    out
}

struct Writer<'a> {
    code: Code<'a>,
    declared: Vec<(&'a str, Range<usize>)>,
    dialect: Dialect,
    left: Vec<(usize, String)>,
}

/// One spot to replace: the new text, and the first piece after what is replaced.
struct Change {
    text: String,
    next: usize,
}

impl<'a> Writer<'a> {
    /// The text of `bytes`, with every name in the pieces `tokens` rewritten.
    fn render(&mut self, tokens: Range<usize>, bytes: Range<usize>) -> String {
        let mut out = String::new();
        let mut cursor = bytes.start;
        let mut at = tokens.start;
        while at < tokens.end {
            match self.change(at) {
                Some(change) => {
                    out.push_str(&self.code.source[cursor..self.code.tokens[at].at.start]);
                    out.push_str(&change.text);
                    // Without a closing parenthesis the replaced part runs to the end of the script.
                    at = change.next.min(self.code.tokens.len());
                    cursor = self.code.tokens[at - 1].at.end;
                }
                None => at += 1,
            }
        }
        out.push_str(&self.code.source[cursor..bytes.end.max(cursor)]);
        out
    }

    fn change(&mut self, at: usize) -> Option<Change> {
        if !self.code.is_name(at) {
            return None;
        }
        let is_member = at > 0 && matches!(self.code.text(at - 1), "." | "?.");
        let root = self.code.text(at);
        if !is_member && self.is_declared(root, at) {
            return None;
        }
        let rule = self
            .dialect
            .rules()
            .iter()
            .filter_map(|(from, to)| Some((self.matches(from, at, is_member)?, *to)))
            // The longest path wins: `insomnia.baseEnvironment` before `insomnia`.
            .max_by_key(|(end, _)| *end);
        let Some((end, to)) = rule else {
            if !is_member && self.dialect.roots().contains(&root) {
                self.leave(at);
            }
            return None;
        };
        self.apply(at, end, to)
    }

    /// The piece following path `from` when it starts at `at`.
    fn matches(&self, from: &str, at: usize, is_member: bool) -> Option<usize> {
        let (path, is_call) = match from.strip_suffix('(') {
            Some(path) => (path, true),
            None => (from, false),
        };
        let (path, wants_member) = match path.strip_prefix('.') {
            Some(path) => (path, true),
            None => (path, false),
        };
        if wants_member != is_member {
            return None;
        }
        let mut next = at;
        for (index, part) in path.split('.').enumerate() {
            if index > 0 {
                if !matches!(self.code.text(next), "." | "?.") {
                    return None;
                }
                next += 1;
            }
            if self.code.text(next) != part {
                return None;
            }
            next += 1;
        }
        if is_call {
            let is_definition = matches!(self.code.text(at.wrapping_sub(1)), "{" | ",")
                && self.code.text(self.code.pair(next) + 1) == "{";
            if self.code.text(next) != "(" || is_definition {
                return None;
            }
        }
        Some(next)
    }

    fn apply(&mut self, at: usize, end: usize, to: To) -> Option<Change> {
        let is_assigned = matches!(self.code.text(end), "=" | "+=" | "++");
        let is_call = self.code.text(end) == "(";
        let done = |text: &str, next: usize| {
            Some(Change {
                text: text.to_owned(),
                next,
            })
        };
        match to {
            To::Name(name) => done(name, end),
            To::Statement(name) if self.is_discarded(at, end) => done(name, end),
            To::Statement(_) => {
                self.leave(at);
                None
            }
            To::Missing => {
                self.leave(at);
                None
            }
            // Turning `req.url = x` into a call would break the syntax.
            _ if is_assigned => {
                self.leave(at);
                None
            }
            To::Call(template) => {
                let (args, next) = self.arguments(end, is_call);
                let text = self.fill(template, &args);
                done(&text, next)
            }
            To::Scoped(scopes, otherwise) => {
                let (args, next) = self.arguments(end, is_call);
                let last = args.get(2).map(|arg| arg.trim_matches(['\'', '"', '`']));
                let scope = scopes.iter().find(|(scope, _)| Some(*scope) == last);
                let name = scope.map_or(otherwise, |(_, name)| name);
                let kept = &args[..args.len().min(2)];
                done(&format!("{name}({})", kept.join(", ")), next)
            }
            To::Keyed { whole, keyed } => {
                let next = self.code.text(end);
                if next == "[" {
                    let close = self.code.pair(end);
                    let inside = self.inside(end + 1..close);
                    return done(&self.fill(keyed, &[inside]), close + 1);
                }
                if matches!(next, "." | "?.")
                    && self.code.is_name(end + 1)
                    && self.code.text(end + 2) != "("
                {
                    let key = format!("'{}'", self.code.text(end + 1));
                    return done(&self.fill(keyed, &[key]), end + 2);
                }
                done(whole, end)
            }
            To::Body { member, bare } => {
                // In `res.getBody()` the parentheses belong to the call.
                let next = match is_call && self.code.pair(end) == end + 1 {
                    true => end + 2,
                    false => end,
                };
                let reads_on = matches!(self.code.text(next), "." | "?." | "[");
                done(if reads_on { member } else { bare }, next)
            }
        }
    }

    /// Whether the call from `at`, opening at `open`, stands alone as a statement.
    fn is_discarded(&self, at: usize, open: usize) -> bool {
        if matches!(self.code.text(self.code.pair(open) + 1), "." | "?." | "[") {
            return false;
        }
        let awaited = at > 0 && self.code.text(at - 1) == "await";
        let start = if awaited { at - 1 } else { at };
        let Some(before) = start.checked_sub(1) else {
            return true;
        };
        match self.code.text(before) {
            ";" | "{" | "}" | ")" => true,
            "=" | ":" | "," | "(" | "[" | "return" | "+" | "?" | "&&" | "||" | "??" => false,
            _ => self.code.tokens[start].starts_line,
        }
    }

    /// Translated arguments of the call opening at `open`, and the piece after the closing mark.
    fn arguments(&mut self, open: usize, is_call: bool) -> (Vec<String>, usize) {
        if !is_call {
            return (vec![], open);
        }
        let close = self.code.pair(open).min(self.code.tokens.len());
        let mut args = vec![];
        let mut start = open + 1;
        let mut at = start;
        while at < close {
            match self.code.text(at) {
                "(" | "[" | "{" => at = self.code.pair(at).min(close),
                "," => {
                    args.push(self.inside(start..at));
                    start = at + 1;
                }
                _ => {}
            }
            at += 1;
        }
        if start < close {
            args.push(self.inside(start..close));
        }
        (args, (close + 1).min(self.code.tokens.len()))
    }

    /// The translated text of a run of pieces.
    fn inside(&mut self, tokens: Range<usize>) -> String {
        if tokens.is_empty() {
            return String::new();
        }
        let bytes =
            self.code.tokens[tokens.start].at.start..self.code.tokens[tokens.end - 1].at.end;
        self.render(tokens, bytes)
    }

    fn fill(&self, template: &str, args: &[String]) -> String {
        let angle = |arg: &str| {
            foreign::rewrite(arg, "<<", ">>", &mut |name| Some(format!("{{{{{name}}}}}")))
        };
        let mut text = template.replace("$*", &args.join(", "));
        // Replace from the highest number so `$1` does not eat part of another placeholder.
        for number in (1..=3).rev() {
            let arg = args.get(number - 1).map_or("undefined", String::as_str);
            text = text.replace(&format!("$<{number}"), &angle(arg));
            text = text.replace(&format!("${number}"), arg);
        }
        text
    }

    fn is_declared(&self, name: &str, at: usize) -> bool {
        self.declared
            .iter()
            .any(|(known, scope)| *known == name && scope.contains(&at))
    }

    /// Scripts run as a function body, so `import` is a syntax error; `import(…)` is not.
    fn leave_imports(&mut self) {
        for (at, token) in self.code.tokens.iter().enumerate() {
            if token.starts_line
                && self.code.text(at) == "import"
                && !matches!(self.code.text(at + 1), "(" | ".")
            {
                let line = self.code.source[..token.at.start].matches('\n').count() + 1;
                self.left.push((line, "import".to_owned()));
            }
        }
    }

    /// Record a leftover name of the old app, with its readable path.
    fn leave(&mut self, at: usize) {
        if !matches!(self.code.text(at + 1), "." | "?." | "(" | "[") {
            return;
        }
        let mut name = self.code.text(at).to_owned();
        let mut next = at + 1;
        while matches!(self.code.text(next), "." | "?.") && self.code.is_name(next + 1) {
            name.push('.');
            name.push_str(self.code.text(next + 1));
            next += 2;
        }
        let start = self.code.tokens[at].at.start;
        let line = self.code.source[..start].matches('\n').count() + 1;
        if !self.left.contains(&(line, name.clone())) {
            self.left.push((line, name));
        }
    }
}
