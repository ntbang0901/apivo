pub(super) mod http_client;
pub(super) mod rest_sharp;

use super::{
    code::Code,
    form::{self, Segment},
    quote::{by_line, java as text},
    request::SnippetPart,
};

/// The `using` lines and program frame, written only when wanted. Each `using` comes with a word that appears in the
/// code when it is needed; lines with the same name stay together.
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

/// The `{ … }` block after an initializer, empty when nothing is set.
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

/// .NET's form class renames non-ASCII names to `=?utf-8?B?…?=`, which servers do not understand, and fails when a
/// name has a quote.
fn is_plain(part: &SnippetPart) -> bool {
    let has_quote = |name: &str| name.contains(['"', '\r', '\n']);
    part.has_ascii_names() && !part.names().any(has_quote)
}

/// Build the body into the variable `form` by hand, for forms the library breaks. Returns the content type.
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
