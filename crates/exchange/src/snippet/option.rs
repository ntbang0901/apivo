use super::{
    SnippetRequest,
    request::{PartContent, SnippetBody},
};
use crate::{Chosen, OptionKind, OptionSpec};

pub(super) const fn toggle(id: &'static str, default: bool) -> OptionSpec {
    OptionSpec {
        id,
        kind: OptionKind::Toggle { default },
    }
}

pub(super) const fn choice(
    id: &'static str,
    default: &'static str,
    values: &'static [&'static str],
) -> OptionSpec {
    OptionSpec {
        id,
        kind: OptionKind::Choice { default, values },
    }
}

const fn number(id: &'static str, default: u32, max: u32) -> OptionSpec {
    OptionSpec {
        id,
        kind: OptionKind::Number { default, max },
    }
}

pub(super) const SPACES: OptionSpec = choice("indentType", "space", &["space", "tab"]);
pub(super) const TABS: OptionSpec = choice("indentType", "tab", &["space", "tab"]);
pub(super) const INDENT_0: OptionSpec = number("indentCount", 0, 8);
pub(super) const INDENT_1: OptionSpec = number("indentCount", 1, 8);
pub(super) const INDENT_2: OptionSpec = number("indentCount", 2, 8);
pub(super) const INDENT_4: OptionSpec = number("indentCount", 4, 8);
/// Theo cách gửi của request, hoặc đặt riêng cho đoạn code này.
pub(super) const FOLLOW: OptionSpec =
    choice("followRedirects", "request", &["request", "on", "off"]);
/// Mili giây, 0 là theo request.
pub(super) const TIMEOUT: OptionSpec = number("timeout", 0, 3_600_000);
pub(super) const TRIM: OptionSpec = toggle("trimBody", false);
pub(super) const FRAME: OptionSpec = toggle("frame", true);

fn declared(specs: &[OptionSpec], id: &str) -> bool {
    specs.iter().any(|spec| spec.id == id)
}

/// Phần thụt vào của mỗi cấp.
pub(super) fn indent(specs: &[OptionSpec], chosen: &Chosen) -> String {
    if !declared(specs, "indentCount") {
        return "  ".to_owned();
    }
    let unit = match chosen.choice("indentType") {
        "tab" => "\t",
        _ => " ",
    };
    unit.repeat(chosen.number("indentCount") as usize)
}

/// Áp các lựa chọn chung vào request, để từng đích không phải lo nữa.
pub(super) fn apply(specs: &[OptionSpec], chosen: &Chosen, request: &mut SnippetRequest) {
    if declared(specs, "followRedirects") {
        match chosen.choice("followRedirects") {
            "on" => request.follow_redirects = true,
            "off" => request.follow_redirects = false,
            _ => {}
        }
    }
    if declared(specs, "timeout") && chosen.number("timeout") > 0 {
        request.timeout_ms = chosen.number("timeout");
    }
    if declared(specs, "trimBody") && chosen.toggle("trimBody") {
        trim(&mut request.body);
    }
}

fn trim(body: &mut SnippetBody) {
    let trim = |text: &mut String| *text = text.trim().to_owned();
    match body {
        SnippetBody::Text(text) => trim(text),
        SnippetBody::Form(fields) => fields.iter_mut().for_each(|(_, value)| trim(value)),
        SnippetBody::Multipart(parts) => {
            for part in parts {
                if let PartContent::Text(text) = &mut part.content {
                    trim(text);
                }
            }
        }
        SnippetBody::None | SnippetBody::File(_) => {}
    }
}
