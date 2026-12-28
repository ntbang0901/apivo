//! Places the shell would replace with another value: `$variable`, `$(…)` and backticks.

use super::{Cursor, Dialect, Lexer};
use crate::Unreadable;

impl Lexer {
    /// `$variable` becomes `{{variable}}` of the app. Anything that has to run to be known stays as text.
    pub(super) fn dollar(&mut self, text: &mut String) -> Result<(), Unreadable> {
        let start = self.source.clone();
        self.source.next();
        if self.dialect == Dialect::PowerShell {
            self.source.take("env:");
        }
        let is_name = |c: char| c.is_ascii_alphanumeric() || c == '_';
        let name = match self.source.peek() {
            Some('(') => {
                let taken = self.balanced(&start)?;
                self.keep_for_later(text, &format!("${taken}"));
                return Ok(());
            }
            Some('{') => {
                self.source.next();
                let inside = self.source.take_while(|c| c != '}');
                if !self.source.take("}") {
                    return Err(start.error("there is a ${ without a closing }"));
                }
                let name = inside.strip_prefix("env:").unwrap_or(&inside);
                if name.is_empty() || !name.chars().all(is_name) {
                    self.keep_for_later(text, &format!("${{{inside}}}"));
                    return Ok(());
                }
                name.to_owned()
            }
            Some(c) if c.is_ascii_alphabetic() || c == '_' => self.source.take_while(is_name),
            _ => {
                text.push('$');
                return Ok(());
            }
        };
        self.out.note(format!(
            "${name} became the variable {{{{{name}}}}}; give it a value before sending"
        ));
        text.push_str(&format!("{{{{{name}}}}}"));
        Ok(())
    }

    fn keep_for_later(&mut self, text: &mut String, taken: &str) {
        self.out.note(format!(
            "the app does not run {}; replace it with the real value",
            shortened(taken)
        ));
        text.push_str(taken);
    }

    /// A whole `( … )` block, including nested brackets.
    fn balanced(&mut self, start: &Cursor) -> Result<String, Unreadable> {
        let mut taken = String::new();
        let mut depth = 0;
        let mut quote = None;
        while let Some(c) = self.source.next() {
            taken.push(c);
            match (c, quote) {
                (c, Some(open)) if c == open => quote = None,
                (_, Some(_)) => {}
                ('\'' | '"', None) => quote = Some(c),
                ('(', None) => depth += 1,
                (')', None) => {
                    depth -= 1;
                    if depth == 0 {
                        return Ok(taken);
                    }
                }
                _ => {}
            }
        }
        Err(start.error("there is a $( without a closing )"))
    }

    pub(super) fn backticks(&mut self, text: &mut String) -> Result<(), Unreadable> {
        let start = self.source.clone();
        self.source.next();
        let inside = self.source.take_while(|c| c != '`');
        if self.source.next().is_none() {
            return Err(start.error("a ` is opened here but never closed"));
        }
        self.keep_for_later(text, &format!("`{inside}`"));
        Ok(())
    }
}

/// The message only needs enough to recognise the spot.
fn shortened(text: &str) -> String {
    const MOST: usize = 40;
    let line = text.lines().next().unwrap_or_default();
    if line.chars().count() <= MOST && line.len() == text.len() {
        return text.to_owned();
    }
    line.chars().take(MOST).chain(['…']).collect()
}
