use super::{super::*, Command, LONG_FLAGS, MULTI_LINE, QUOTES, Terminal};
use crate::snippet::{
    form::{encode, quoted},
    option::{FOLLOW, INDENT_0, SPACES, TIMEOUT, TRIM, choice, toggle},
    request::file_name,
};

const SHELL: OptionSpec = choice("shell", "sh", &["sh", "cmd", "powershell"]);
/// curl mặc định đổi POST thành GET khi theo chuyển hướng 301, 302 và 303.
const KEEP_METHOD: OptionSpec = toggle("keepMethod", false);
const SILENT: OptionSpec = toggle("silent", false);

pub(in crate::snippet) static TARGET: Target = Target {
    id: "curl",
    language: "Shell",
    library: "cURL",
    highlight: "shell",
    options: &[
        SHELL,
        MULTI_LINE,
        LONG_FLAGS,
        QUOTES,
        SPACES,
        INDENT_0,
        FOLLOW,
        KEEP_METHOD,
        TIMEOUT,
        TRIM,
        SILENT,
    ],
    logins: &["basic", "digest", "ntlm", "awsv4"],
    lacks: &[],
    types_forms: true,
    joins_headers: false,
    write,
};

fn write(request: &SnippetRequest, chosen: &Chosen, code: &mut Code) {
    let terminal = match chosen.choice("shell") {
        "cmd" => Terminal::Cmd,
        "powershell" => Terminal::PowerShell,
        _ => Terminal::Posix,
    };
    // Trong PowerShell bản cũ, `curl` là tên khác của một lệnh có sẵn.
    let name = match terminal {
        Terminal::PowerShell => "curl.exe",
        _ => "curl",
    };
    let mut curl = Command::new(name, chosen);
    curl.terminal = terminal;
    if chosen.toggle("silent") {
        curl.head(curl.flag("--silent", "-s"));
    }
    if request.follow_redirects {
        curl.head(curl.flag("--location", "-L"));
        if chosen.toggle("keepMethod") {
            curl.head("--post301 --post302 --post303");
        }
    }
    method(request, &mut curl);
    // Không có cờ này curl hiểu ngoặc nhọn và ngoặc vuông là một dãy URL.
    if request.url.contains(['{', '}', '[', ']']) {
        curl.head(curl.flag("--globoff", "-g"));
    }
    curl.head(&curl.quote(&request.url));
    login(request, &mut curl);
    for (name, value) in &request.headers {
        // Dấu chấm phẩy là cách curl gửi một header trống.
        let header = if value.is_empty() {
            format!("{name};")
        } else {
            format!("{name}: {value}")
        };
        curl.option("--header", "-H", &header);
    }
    body(request, &mut curl);
    if request.timeout_ms > 0 {
        let flag = curl.flag("--max-time", "-m");
        curl.push(format!("{flag} {}", request.timeout_seconds()));
    }
    if !request.verify_tls {
        curl.push(curl.flag("--insecure", "-k"));
    }
    if request.http2 {
        curl.push("--http2");
    }
    curl.write(chosen, code);
}

fn method(request: &SnippetRequest, curl: &mut Command) {
    let implied = if request.has_body() { "POST" } else { "GET" };
    if request.is(implied) {
        return;
    }
    if request.is("HEAD") && !request.has_body() {
        // -X HEAD làm curl đứng đợi một body không bao giờ tới.
        curl.head(curl.flag("--head", "-I"));
    } else {
        let flag = curl.flag("--request", "-X");
        curl.head(&format!("{flag} {}", curl.word(&request.method)));
    }
}

fn login(request: &SnippetRequest, curl: &mut Command) {
    let Some(login) = &request.login else {
        return;
    };
    match login.kind.as_str() {
        "digest" => curl.push("--digest"),
        "ntlm" => curl.push("--ntlm"),
        "awsv4" => curl.option("--aws-sigv4", "--aws-sigv4", &login.aws_scope()),
        _ => {}
    }
    curl.option("--user", "-u", &login.pair());
}

fn body(request: &SnippetRequest, curl: &mut Command) {
    let is_plain = matches!(request.body, SnippetBody::Text(_) | SnippetBody::File(_));
    if is_plain && request.header("content-type").is_none() {
        // curl tự đặt kiểu form cho mọi body nếu không bảo nó bỏ đi.
        curl.option("--header", "-H", "Content-Type:");
    }
    match &request.body {
        SnippetBody::None => {}
        // -d hiểu "@" ở đầu là tên file.
        SnippetBody::Text(text) if text.starts_with('@') => {
            curl.option("--data-raw", "--data-raw", text);
        }
        SnippetBody::Text(text) => curl.option("--data-raw", "-d", text),
        SnippetBody::Form(fields) => {
            for (name, value) in fields {
                if name.is_empty() {
                    // --data-urlencode bỏ mất dấu bằng đứng đầu.
                    curl.option("--data-raw", "-d", &format!("={}", encode(value)));
                    continue;
                }
                let field = format!("{}={value}", encode(name));
                curl.option("--data-urlencode", "--data-urlencode", &field);
            }
        }
        SnippetBody::Multipart(parts) => parts.iter().for_each(|one| part(one, curl)),
        SnippetBody::File(path) => {
            curl.option("--data-binary", "--data-binary", &format!("@{path}"));
        }
    }
}

fn part(part: &SnippetPart, curl: &mut Command) {
    let name = quoted(&part.name);
    let kind = part.content_type.as_deref();
    let kind = kind.map_or(String::new(), |kind| format!(";type={kind}"));
    match &part.content {
        PartContent::Text(text) if kind.is_empty() => {
            // --form hiểu "@", "<", dấu nháy và dấu chấm phẩy theo nghĩa riêng.
            let is_plain = !text.starts_with(['@', '<', '"']) && !text.contains(';');
            let (long, short) = if is_plain {
                ("--form", "-F")
            } else {
                ("--form-string", "--form-string")
            };
            curl.option(long, short, &format!("{name}={text}"));
        }
        PartContent::Text(text) => {
            curl.option("--form", "-F", &format!("{name}={}{kind}", inner(text)));
        }
        PartContent::File {
            path, name: file, ..
        } => {
            let file = if file_name(path) == file {
                String::new()
            } else {
                format!(";filename={}", inner(file))
            };
            curl.option(
                "--form",
                "-F",
                &format!("{name}=@{}{kind}{file}", inner(path)),
            );
        }
    }
}

/// Cặp nháy mà chính curl đọc, nằm bên trong cặp nháy của shell.
fn inner(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}
