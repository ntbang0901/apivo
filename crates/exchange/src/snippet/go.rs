use std::collections::BTreeSet;

use super::{
    form::quoted,
    option::{FOLLOW, FRAME, INDENT_1, TABS, TIMEOUT, TRIM},
    quote::{go_text, java as text},
    *,
};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "go",
    language: "Go",
    library: "net/http",
    highlight: "go",
    options: &[FRAME, TABS, INDENT_1, FOLLOW, TIMEOUT, TRIM],
    logins: &["basic"],
    lacks: &[],
    types_forms: false,
    joins_headers: false,
    write,
};

type Imports = BTreeSet<&'static str>;

fn write(request: &SnippetRequest, chosen: &Chosen, code: &mut Code) {
    let mut imports = Imports::from(["fmt", "io", "log", "net/http"]);
    let mut inside = code.child();
    let framed = chosen.toggle("frame");
    inside.framed(framed, "func main() {", "}", |code| {
        program(request, &mut imports, code);
    });
    if framed {
        code.line("package main");
        code.blank();
        code.block("import (", ")", |code| {
            for name in &imports {
                code.line(text(name));
            }
        });
        code.blank();
    }
    code.append(inside);
}

fn check(code: &mut Code) {
    code.block("if err != nil {", "}", |code| code.line("log.Fatal(err)"));
}

fn program(request: &SnippetRequest, imports: &mut Imports, code: &mut Code) {
    let body = body(request, imports, code);
    let method = text(&request.method);
    let url = text(&request.url);
    code.line(format!(
        "request, err := http.NewRequest({method}, {url}, {body})"
    ));
    check(code);
    for (name, value) in &request.headers {
        if name.eq_ignore_ascii_case("host") {
            code.line(format!("request.Host = {}", text(value)));
        } else {
            let (name, value) = (text(name), text(value));
            code.line(format!("request.Header.Add({name}, {value})"));
        }
    }
    if let SnippetBody::Multipart(_) = request.body {
        code.line("request.Header.Set(\"Content-Type\", form.FormDataContentType())");
    }
    if let Some(login) = &request.login {
        let (user, password) = (text(&login.user()), text(login.password()));
        code.line(format!("request.SetBasicAuth({user}, {password})"));
    }
    code.blank();
    client(request, imports, code);
    code.line("response, err := client.Do(request)");
    check(code);
    code.line("defer response.Body.Close()");
    code.blank();
    code.line("data, err := io.ReadAll(response.Body)");
    check(code);
    code.line("fmt.Println(string(data))");
}

fn client(request: &SnippetRequest, imports: &mut Imports, code: &mut Code) {
    let mut fields = vec![];
    if request.timeout_ms > 0 {
        imports.insert("time");
        fields.push(format!(
            "Timeout: {} * time.Millisecond",
            request.timeout_ms
        ));
    }
    if !request.follow_redirects {
        let check = "CheckRedirect: func(*http.Request, []*http.Request) error { return http.ErrUseLastResponse }";
        fields.push(check.to_owned());
    }
    if !request.verify_tls {
        imports.insert("crypto/tls");
        // Setting a TLS config makes Go stop using HTTP/2 unless told to try it.
        let http2 = if request.http2 {
            ", ForceAttemptHTTP2: true"
        } else {
            ""
        };
        fields.push(format!(
            "Transport: &http.Transport{{TLSClientConfig: &tls.Config{{InsecureSkipVerify: true}}{http2}}}"
        ));
    }
    if fields.is_empty() {
        code.line("client := &http.Client{}");
        return;
    }
    code.block("client := &http.Client{", "}", |code| {
        for field in fields {
            code.line(format!("{field},"));
        }
    });
}

/// Write the setup and return the body expression.
fn body(request: &SnippetRequest, imports: &mut Imports, code: &mut Code) -> &'static str {
    match &request.body {
        SnippetBody::None => return "nil",
        SnippetBody::Text(body) => {
            imports.insert("strings");
            code.line(format!("body := strings.NewReader({})", go_text(body)));
            code.blank();
            return "body";
        }
        SnippetBody::Form(fields) => {
            imports.extend(["net/url", "strings"]);
            code.line("form := url.Values{}");
            for (name, value) in fields {
                code.line(format!("form.Add({}, {})", text(name), text(value)));
            }
            code.blank();
            return "strings.NewReader(form.Encode())";
        }
        SnippetBody::File(path) => {
            imports.extend(["bytes", "os"]);
            code.line(format!("file, err := os.ReadFile({})", text(path)));
            check(code);
            code.blank();
            return "bytes.NewReader(file)";
        }
        SnippetBody::Multipart(parts) => {
            imports.extend(["bytes", "mime/multipart"]);
            code.line("body := &bytes.Buffer{}");
            code.line("form := multipart.NewWriter(body)");
            for part in parts {
                multipart(part, imports, code);
            }
            code.line("form.Close()");
        }
    }
    code.blank();
    "body"
}

fn multipart(part: &SnippetPart, imports: &mut Imports, code: &mut Code) {
    if let (PartContent::Text(value), None) = (&part.content, &part.content_type) {
        code.line(format!(
            "form.WriteField({}, {})",
            text(&part.name),
            go_text(value)
        ));
        return;
    }
    imports.insert("net/textproto");
    let mut disposition = format!("form-data; name=\"{}\"", quoted(&part.name));
    if let PartContent::File { name, .. } = &part.content {
        disposition += &format!("; filename=\"{}\"", quoted(name));
    }
    code.block("{", "}", |code| {
        code.block(
            "part, err := form.CreatePart(textproto.MIMEHeader{",
            "})",
            |code| {
                code.line(format!(
                    "\"Content-Disposition\": {{{}}},",
                    text(&disposition)
                ));
                if let Some(kind) = &part.content_type {
                    code.line(format!("\"Content-Type\": {{{}}},", text(kind)));
                }
            },
        );
        check(code);
        match &part.content {
            PartContent::Text(value) => {
                code.line(format!("io.WriteString(part, {})", go_text(value)));
            }
            PartContent::File { path, .. } => {
                imports.insert("os");
                code.line(format!("file, err := os.ReadFile({})", text(path)));
                check(code);
                code.line("part.Write(file)");
            }
        }
    });
}
