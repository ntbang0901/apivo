use std::fmt::Display;

/// Gathers lines of code, indenting by level.
pub(super) struct Code {
    text: String,
    unit: String,
    depth: usize,
}

impl Code {
    pub fn new(unit: String) -> Self {
        Self {
            text: String::new(),
            unit,
            depth: 0,
        }
    }

    /// Add a line at the current level. A multi-line string inside `line` is kept as is, since indenting would
    /// change its content.
    pub fn line(&mut self, line: impl Display) {
        let line = line.to_string();
        if !line.is_empty() {
            self.text += &self.unit.repeat(self.depth);
            self.text += &line;
        }
        self.text.push('\n');
    }

    pub fn lines(&mut self, lines: &[&str]) {
        for line in lines {
            self.line(line);
        }
    }

    /// Write ahead a part whose preceding part is not known yet, such as code below the import lines.
    pub fn child(&self) -> Self {
        Self {
            text: String::new(),
            unit: self.unit.clone(),
            depth: self.depth,
        }
    }

    pub fn append(&mut self, child: Self) {
        self.text += &child.text;
    }

    pub fn blank(&mut self) {
        self.line("");
    }

    pub fn nest(&mut self, inside: impl FnOnce(&mut Self)) {
        self.depth += 1;
        inside(self);
        self.depth -= 1;
    }

    /// A multi-line expression to be placed one level deeper.
    pub fn nested<T>(&mut self, inside: impl FnOnce(&Self) -> T) -> T {
        self.depth += 1;
        let value = inside(self);
        self.depth -= 1;
        value
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// Tells whether the written code uses a name, so it is only imported then.
    pub fn mentions(&self, name: &str) -> bool {
        self.text.contains(name)
    }

    pub fn block(
        &mut self,
        open: impl Display,
        close: impl Display,
        inside: impl FnOnce(&mut Self),
    ) {
        self.line(open);
        self.nest(inside);
        self.line(close);
    }

    /// Wrap `inside` in a program frame when the user wants one.
    pub fn framed(
        &mut self,
        framed: bool,
        open: impl Display,
        close: impl Display,
        inside: impl FnOnce(&mut Self),
    ) {
        if framed {
            self.block(open, close, inside);
        } else {
            inside(self);
        }
    }

    /// Chained segments, each on its own line one level deeper.
    pub fn hang(&self, pieces: &[String], between: &str) -> String {
        let indent = self.unit.repeat(self.depth + 1);
        pieces.join(&format!("{between}\n{indent}"))
    }

    /// An `open … close` block with one entry per line, to place inside a line. Written compactly when empty.
    pub fn list(&self, open: &str, items: &[String], close: &str) -> String {
        self.rows(open, items, ",", close)
    }

    pub fn rows(&self, open: &str, items: &[String], between: &str, close: &str) -> String {
        if items.is_empty() {
            return format!("{open}{close}");
        }
        let outer = self.unit.repeat(self.depth);
        let rows = items.join(&format!("{between}\n{outer}{}", self.unit));
        format!("{open}\n{outer}{}{rows}\n{outer}{close}", self.unit)
    }

    /// Drop trailing blank lines.
    pub fn finish(self) -> String {
        self.text.trim_end_matches('\n').to_owned()
    }
}
