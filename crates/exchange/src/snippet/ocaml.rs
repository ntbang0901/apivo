use super::{
    form::{self, Segment},
    option::{INDENT_2, SPACES, TIMEOUT, TRIM},
    quote::ocaml as text,
    *,
};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "ocaml-cohttp",
    language: "OCaml",
    library: "Cohttp",
    highlight: "ocaml",
    options: &[SPACES, INDENT_2, TIMEOUT, TRIM],
    logins: &["basic"],
    lacks: &[Gap::Redirects, Gap::Insecure, Gap::Http2],
    types_forms: false,
    joins_headers: false,
    write,
};

fn write(request: &SnippetRequest, _: &Chosen, code: &mut Code) {
    code.line("open Lwt.Syntax");
    code.blank();
    code.line("let main () =");
    code.nest(|code| {
        code.line(format!("let uri = Uri.of_string {} in", text(&request.url)));
        let form = match &request.body {
            SnippetBody::Multipart(parts) => Some(form::multipart(parts)),
            _ => None,
        };
        headers(request, form.as_ref().map(|form| &*form.content_type), code);
        let body = body(request, form.map(|form| form.segments), code);
        if let Some(body) = &body {
            code.line(format!("let body = Cohttp_lwt.Body.of_string {body} in"));
        }
        let argument = if body.is_some() { " ~body" } else { "" };
        code.line(format!(
            "let* _, reply = Cohttp_lwt_unix.Client.call ~headers{argument} {} uri in",
            method(&request.method)
        ));
        code.line("let* text = Cohttp_lwt.Body.to_string reply in");
        code.line("Lwt_io.printl text");
    });
    code.blank();
    match request.timeout_ms {
        0 => code.line("let () = Lwt_main.run (main ())"),
        millis => {
            let seconds = f64::from(millis) / 1000.0;
            code.line(format!(
                "let () = Lwt_main.run (Lwt_unix.with_timeout {seconds:?} main)"
            ));
        }
    }
}

fn headers(request: &SnippetRequest, form_type: Option<&str>, code: &mut Code) {
    let row = |name: &str, value: &str| format!("({}, {})", text(name), text(value));
    let mut rows: Vec<_> = request
        .headers
        .iter()
        .map(|(name, value)| row(name, value))
        .collect();
    rows.extend(form_type.map(|kind| row("Content-Type", kind)));
    if rows.is_empty() {
        code.line("let headers = Cohttp.Header.init () in");
    } else {
        code.block("let headers = Cohttp.Header.of_list [", "] in", |code| {
            for row in rows {
                code.line(format!("{row};"));
            }
        });
    }
    if let Some(login) = &request.login {
        code.line(format!(
            "let headers = Cohttp.Header.add_authorization headers (`Basic ({}, {})) in",
            text(&login.user()),
            text(login.password())
        ));
    }
}

fn method(method: &str) -> String {
    let known = [
        "GET", "POST", "HEAD", "DELETE", "PATCH", "PUT", "OPTIONS", "TRACE", "CONNECT",
    ];
    if known.contains(&method) {
        format!("`{method}")
    } else {
        format!("(`Other {})", text(method))
    }
}

fn read(path: &str) -> String {
    format!(
        "In_channel.with_open_bin {} In_channel.input_all",
        text(path)
    )
}

fn body(request: &SnippetRequest, form: Option<Vec<Segment>>, code: &mut Code) -> Option<String> {
    Some(match &request.body {
        SnippetBody::None => return None,
        SnippetBody::Text(body) => text(body),
        SnippetBody::Form(fields) => text(&form::encoded(fields)),
        SnippetBody::File(path) => format!("({})", read(path)),
        SnippetBody::Multipart(_) => {
            code.block("let content = String.concat \"\" [", "] in", |code| {
                for segment in form.unwrap_or_default() {
                    code.line(match segment {
                        Segment::Text(value) => format!("{};", text(&value)),
                        Segment::File(path) => format!("{};", read(&path)),
                    });
                }
            });
            "content".to_owned()
        }
    })
}
