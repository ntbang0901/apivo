use std::{borrow::Cow, env, time::Duration};

use crate::args::{Color, DisplayArgs};

/// How to print to the terminal.
#[derive(Clone, Copy, Debug)]
pub struct Style {
    pub color: bool,
    /// Use symbols beyond ASCII.
    pub unicode: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum Tone {
    Strong,
    Dim,
    Good,
    Bad,
    Warn,
    Key,
    Number,
    Word,
}

#[derive(Clone, Copy, Debug)]
pub enum Mark {
    Item,
    Pass,
    Fail,
    Skip,
    Sub,
    Retry,
    Dot,
}

impl Style {
    /// `is_terminal` says whether the output is a screen. Files and pipes get no color.
    pub fn choose(display: &DisplayArgs, is_terminal: bool) -> Self {
        let set = |name: &str| env::var_os(name).unwrap_or_default();
        let color = match display.color {
            Color::On => true,
            Color::Off => false,
            Color::Auto => is_terminal && set("NO_COLOR").is_empty() && set("TERM") != "dumb",
        };
        Self {
            color,
            unicode: !display.disable_unicode,
        }
    }

    pub fn paint(self, tone: Tone, text: &str) -> String {
        if !self.color || text.is_empty() {
            return text.to_owned();
        }
        let code = match tone {
            Tone::Strong => 1,
            Tone::Dim => 2,
            Tone::Bad => 31,
            Tone::Good => 32,
            Tone::Warn | Tone::Number => 33,
            Tone::Word => 35,
            Tone::Key => 36,
        };
        format!("\x1b[{code}m{text}\x1b[0m")
    }

    pub fn mark(self, mark: Mark) -> &'static str {
        match (mark, self.unicode) {
            (Mark::Item, true) => "▸",
            (Mark::Item, false) => ">",
            (Mark::Pass, true) => "✓",
            (Mark::Pass, false) => "OK",
            (Mark::Fail, true) => "✗",
            (Mark::Fail, false) => "X",
            (Mark::Skip, true) => "○",
            (Mark::Skip, false) => "-",
            (Mark::Sub, true) => "↳",
            (Mark::Sub, false) => "+",
            (Mark::Retry, true) => "↻",
            (Mark::Retry, false) => "~",
            (Mark::Dot, true) => "·",
            (Mark::Dot, false) => "|",
        }
    }
}

/// Removes control characters, because a response may contain codes that recolor, erase lines or retitle the terminal.
pub fn clean(text: &str) -> Cow<'_, str> {
    let harmful = |c: char| c.is_control() && c != '\n' && c != '\t';
    if !text.contains(harmful) {
        return Cow::Borrowed(text);
    }
    let safe = text.chars().filter(|&c| c != '\r');
    Cow::Owned(
        safe.map(|c| if harmful(c) { '\u{fffd}' } else { c })
            .collect(),
    )
}

/// A text table; the last column is not padded.
pub fn table(rows: &[Vec<String>]) -> String {
    let mut widths = vec![];
    for row in rows {
        widen(&mut widths, row);
    }
    rows.iter().map(|row| line(&widths, row)).collect()
}

pub fn widen(widths: &mut Vec<usize>, row: &[String]) {
    widths.resize(widths.len().max(row.len()), 0);
    for (width, cell) in widths.iter_mut().zip(row) {
        *width = (*width).max(cell.chars().count());
    }
}

pub fn line(widths: &[usize], row: &[String]) -> String {
    let mut said = String::new();
    for (width, cell) in widths.iter().zip(row) {
        said += &format!("{cell:width$}  ");
    }
    said.truncate(said.trim_end().len());
    said.push('\n');
    said
}

pub fn size(bytes: u64) -> String {
    if bytes < 1000 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    let mut unit = "B";
    for next in ["KB", "MB", "GB", "TB"] {
        // Compare the rounded number, so 999,999 bytes do not become "1000 KB".
        if value < 999.95 {
            break;
        }
        value /= 1000.0;
        unit = next;
    }
    format!("{} {unit}", short(value, 1))
}

pub fn time(time: Duration) -> String {
    let millis = time.as_secs_f64() * 1000.0;
    if millis < 9.95 {
        return format!("{} ms", short(millis, 1));
    }
    if millis < 999.5 {
        return format!("{millis:.0} ms");
    }
    if millis < 59_995.0 {
        return format!("{} s", short(millis / 1000.0, 2));
    }
    let seconds = (millis / 1000.0).round() as u64;
    format!("{} min {} s", seconds / 60, seconds % 60)
}

/// Rounds, then drops trailing zeros.
fn short(value: f64, digits: usize) -> String {
    let text = format!("{value:.digits$}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAIN: Style = Style {
        color: false,
        unicode: true,
    };

    #[test]
    fn control_characters_never_reach_the_terminal() {
        assert_eq!(clean("a\x1b]0;x\x07b"), "a\u{fffd}]0;x\u{fffd}b");
        assert_eq!(clean("\u{9b}31m"), "\u{fffd}31m");
        assert_eq!(clean("dòng 1\r\ndòng\t2"), "dòng 1\ndòng\t2");
        assert!(matches!(clean("bình thường"), Cow::Borrowed(_)));
    }

    #[test]
    fn sizes_and_times_are_short() {
        for (bytes, text) in [
            (0, "0 B"),
            (999, "999 B"),
            (1_000, "1 KB"),
            (1_260, "1.3 KB"),
            (999_999, "1 MB"),
            (25_300_000, "25.3 MB"),
        ] {
            assert_eq!(size(bytes), text);
        }
        for (micros, text) in [
            (0, "0 ms"),
            (340, "0.3 ms"),
            (9_960, "10 ms"),
            (22_400, "22 ms"),
            (999_700, "1 s"),
            (1_250_000, "1.25 s"),
            (61_000_000, "1 min 1 s"),
            (3_600_000_000, "60 min 0 s"),
        ] {
            assert_eq!(time(Duration::from_micros(micros)), text);
        }
    }

    #[test]
    fn colour_and_symbols_can_be_turned_off() {
        assert_eq!(PLAIN.paint(Tone::Bad, "x"), "x");
        let colour = Style {
            color: true,
            unicode: false,
        };
        assert_eq!(colour.paint(Tone::Bad, "x"), "\x1b[31mx\x1b[0m");
        assert_eq!(colour.paint(Tone::Bad, ""), "");
        assert!(colour.mark(Mark::Pass).is_ascii());
    }
}
