pub(super) mod http_client;
pub(super) mod rest_sharp;

use super::code::Code;

/// Các dòng `using` và khung chương trình, chỉ viết khi người dùng muốn. Mỗi `using` đi với một chữ
/// có trong code khi cần tới nó.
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
    for (name, used) in usings {
        if program.mentions(used) {
            code.line(format!("using {name};"));
        }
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
