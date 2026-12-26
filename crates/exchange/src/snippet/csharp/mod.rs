pub(super) mod http_client;
pub(super) mod rest_sharp;

use super::{
    code::Code,
    form::{self, Segment},
    quote::{by_line, java as text},
    request::SnippetPart,
};

/// Các dòng `using` và khung chương trình, chỉ viết khi người dùng muốn. Mỗi `using` đi với một chữ
/// có trong code khi cần tới nó; những dòng cùng tên đứng cạnh nhau.
fn program(code: &mut Code, framed: bool, usings: &[(&str, &str)], inside: impl FnOnce(&mut Code)) {
    if !framed {
        inside(code);
        return;
    }
    let mut program = code.child();
    program.line("class Program");
    program.block("{", "}", |code| {
        code.line("static async Task Main()");
        code.block("{", "}", inside);
    });
    let used = usings.iter().filter(|(_, word)| program.mentions(word));
    let mut names: Vec<_> = used.map(|(name, _)| name).collect();
    names.dedup();
    for name in names {
        code.line(format!("using {name};"));
    }
    code.blank();
    code.append(program);
}

/// Khối `{ … }` theo sau một lời khởi tạo, trống khi không đặt gì.
fn initializer(rows: &[String], code: &mut Code) {
    if rows.is_empty() {
        return;
    }
    code.block("{", "};", |code| {
        for row in rows {
            code.line(format!("{row},"));
        }
    });
}

/// Lớp ghép form của .NET đổi tên có dấu thành dạng `=?utf-8?B?…?=` mà server không hiểu, và báo lỗi
/// khi tên có dấu nháy.
fn is_plain(part: &SnippetPart) -> bool {
    let has_quote = |name: &str| name.contains(['"', '\r', '\n']);
    part.has_ascii_names() && !part.names().any(has_quote)
}

/// Tự ghép body vào biến `form`, cho những form mà thư viện làm hỏng. Trả về kiểu nội dung.
fn joined(parts: &[SnippetPart], code: &mut Code) -> String {
    let form = form::multipart(parts);
    code.blank();
    code.line("var form = new MemoryStream();");
    for segment in &form.segments {
        let piece = match segment {
            Segment::Text(value) => {
                let lines = code.hang(&by_line(value, text), " +");
                format!("Encoding.UTF8.GetBytes({lines})")
            }
            Segment::File(path) => format!("File.ReadAllBytes({})", text(path)),
        };
        code.line(format!("form.Write({piece});"));
    }
    form.content_type
}
