use std::fmt::Display;

/// Gom các dòng code, tự thụt vào theo cấp.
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

    /// Thêm một dòng ở cấp hiện tại. Chuỗi nhiều dòng nằm trong `line` giữ nguyên, vì thụt vào là
    /// làm đổi nội dung của nó.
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

    /// Viết trước một phần mà phần đứng trên nó còn chưa biết, ví dụ code nằm dưới các dòng import.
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

    /// Biểu thức nhiều dòng sẽ đặt ở cấp sâu hơn một bậc.
    pub fn nested<T>(&mut self, inside: impl FnOnce(&Self) -> T) -> T {
        self.depth += 1;
        let value = inside(self);
        self.depth -= 1;
        value
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// Để biết đoạn code đã viết có dùng tới một tên hay không, rồi mới import tên đó.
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

    /// Bọc `inside` trong khung chương trình khi người dùng muốn có khung.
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

    /// Các đoạn nối nhau, mỗi đoạn một dòng thụt thêm một cấp.
    pub fn hang(&self, pieces: &[String], between: &str) -> String {
        let indent = self.unit.repeat(self.depth + 1);
        pieces.join(&format!("{between}\n{indent}"))
    }

    /// Khối `mở … đóng` mỗi mục một dòng, để đặt vào giữa một dòng. Trống thì viết liền.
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

    /// Đầu và cuối không có dòng trống, giữa không có hai dòng trống liền nhau do các phần bị bỏ.
    pub fn finish(self) -> String {
        self.text.trim_end_matches('\n').to_owned()
    }
}
