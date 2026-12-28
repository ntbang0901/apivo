use super::{
    form::{self, Segment},
    option::{FOLLOW, INDENT_4, SPACES, TIMEOUT, TRIM},
    quote::{by_line, powershell as text},
    *,
};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "powershell",
    language: "PowerShell",
    library: "Invoke-WebRequest",
    highlight: "powershell",
    options: &[SPACES, INDENT_4, FOLLOW, TIMEOUT, TRIM],
    logins: &["basic"],
    lacks: &[Gap::HeaderLetters],
    types_forms: false,
    joins_headers: true,
    write,
};

fn bytes(value: &str, code: &Code) -> String {
    // Strings with Windows line breaks have to be split out, since a .ps1 file may change line endings.
    let pieces = if value.contains('\r') {
        by_line(value, text)
    } else {
        vec![text(value)]
    };
    format!(
        "[Text.Encoding]::UTF8.GetBytes({})",
        code.hang(&pieces, " +")
    )
}

fn read(path: &str) -> String {
    format!("[IO.File]::ReadAllBytes((Resolve-Path {}))", text(path))
}

fn write(request: &SnippetRequest, _: &Chosen, code: &mut Code) {
    let mut kind = request.header("content-type").map(str::to_owned);
    let mut arguments = vec![format!("-Uri {}", text(&request.url))];
    arguments.push(if request.needs(Gap::Method) {
        format!("-CustomMethod {}", text(&request.method))
    } else {
        format!("-Method {}", text(&request.method))
    });
    if headers(request, code) {
        arguments.push("-Headers $headers".to_owned());
    }
    match &request.body {
        SnippetBody::None => {}
        // Given a string, old PowerShell sends ISO-8859-1 and breaks non-ASCII text.
        SnippetBody::Text(body) => {
            code.line(format!("$body = {}", bytes(body, code)));
            arguments.push("-Body $body".to_owned());
        }
        SnippetBody::Form(fields) => {
            code.line(format!("$body = {}", bytes(&form::encoded(fields), code)));
            arguments.push("-Body $body".to_owned());
        }
        SnippetBody::File(path) => arguments.push(format!("-InFile {}", text(path))),
        SnippetBody::Multipart(parts) => {
            let form = form::multipart(parts);
            multipart(&form.segments, code);
            kind = Some(form.content_type);
            arguments.push("-Body $body.ToArray()".to_owned());
        }
    }
    if let Some(kind) = kind {
        arguments.push(format!("-ContentType {}", text(&kind)));
    }
    limits(request, &mut arguments);
    if !code.is_empty() {
        code.blank();
    }
    let arguments = code.hang(&arguments, " `");
    code.line(format!("$response = Invoke-WebRequest {arguments}"));
    code.line("$response.Content");
}

fn headers(request: &SnippetRequest, code: &mut Code) -> bool {
    let row = |(name, value): &(String, String)| format!("{} = {}", text(name), text(value));
    let mut rows: Vec<_> = request.headers_but_type().map(row).collect();
    if let Some(login) = &request.login {
        let pair = bytes(&login.pair(), code);
        rows.push(format!(
            "'Authorization' = 'Basic ' + [Convert]::ToBase64String({pair})"
        ));
    }
    if rows.is_empty() {
        return false;
    }
    code.block("$headers = @{", "}", |code| {
        for row in rows {
            code.line(row);
        }
    });
    true
}

fn multipart(segments: &[Segment], code: &mut Code) {
    code.line("$body = [IO.MemoryStream]::new()");
    for segment in segments {
        let piece = match segment {
            Segment::Text(value) => bytes(value, code),
            Segment::File(path) => read(path),
        };
        code.line(format!("$part = {piece}"));
        code.line("$body.Write($part, 0, $part.Length)");
    }
}

fn limits(request: &SnippetRequest, arguments: &mut Vec<String>) {
    if !request.follow_redirects {
        arguments.push("-MaximumRedirection 0".to_owned());
    }
    if request.timeout_ms > 0 {
        // This command only takes whole seconds.
        arguments.push(format!("-TimeoutSec {}", request.timeout_ms.div_ceil(1000)));
    }
    if !request.verify_tls {
        arguments.push("-SkipCertificateCheck".to_owned());
    }
    if request.http2 {
        arguments.push("-HttpVersion 2.0".to_owned());
    }
}
