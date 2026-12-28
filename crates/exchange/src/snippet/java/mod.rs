pub(super) mod net_http;
pub(super) mod ok_http;
pub(super) mod unirest;

use super::{code::Code, quote};

fn text(text: &str) -> String {
    quote::java(text)
}

/// A multi-line string as one substring per line.
fn long_text(text: &str, code: &Code) -> String {
    code.hang(&quote::by_line(text, quote::java), " +")
}

/// The program frame with import lines, written only when wanted.
fn program(code: &mut Code, framed: bool, imports: &[&str], inside: impl FnOnce(&mut Code)) {
    if !framed {
        inside(code);
        return;
    }
    let mut imports = imports.to_vec();
    imports.sort_unstable();
    for name in imports {
        code.line(format!("import {name};"));
    }
    code.blank();
    code.block("public class Main {", "}", |code| {
        code.block(
            "public static void main(String[] args) throws Exception {",
            "}",
            inside,
        );
    });
}
