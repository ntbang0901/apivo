use super::{
    form::{self, Segment, strict_url},
    option::{FRAME, INDENT_2, SPACES, TIMEOUT, TRIM},
    quote::{by_line, c},
    *,
};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "objc-nsurlsession",
    language: "Objective-C",
    library: "NSURLSession",
    highlight: "objectivec",
    options: &[FRAME, SPACES, INDENT_2, TIMEOUT, TRIM],
    logins: &["basic"],
    lacks: &[Gap::HeaderLetters, Gap::AlwaysRedirects, Gap::Insecure],
    types_forms: false,
    joins_headers: true,
    write,
};

fn text(text: &str) -> String {
    format!("@{}", c(text))
}

fn data(value: &str, code: &Code) -> String {
    let lines = code.hang(&by_line(value, c), "");
    format!("[@{lines} dataUsingEncoding:NSUTF8StringEncoding]")
}

fn write(request: &SnippetRequest, chosen: &Chosen, code: &mut Code) {
    let framed = chosen.toggle("frame");
    if framed {
        code.line("#import <Foundation/Foundation.h>");
        code.blank();
    }
    code.framed(framed, "int main(void) {", "}", |code| {
        code.framed(framed, "@autoreleasepool {", "}", |code| {
            build(request, code);
            code.blank();
            code.line("dispatch_semaphore_t done = dispatch_semaphore_create(0);");
            code.block(
                "[[NSURLSession.sharedSession dataTaskWithRequest:request completionHandler:^(NSData *data, NSURLResponse *response, NSError *error) {",
                "}] resume];",
                |code| {
                    code.block("if (error) {", "} else {", |code| {
                        code.line("NSLog(@\"%@\", error);");
                    });
                    code.nest(|code| {
                        code.line("NSLog(@\"%@\", [[NSString alloc] initWithData:data encoding:NSUTF8StringEncoding]);");
                    });
                    code.line("}");
                    code.line("dispatch_semaphore_signal(done);");
                },
            );
            code.line("dispatch_semaphore_wait(done, DISPATCH_TIME_FOREVER);");
        });
        if framed {
            code.line("return 0;");
        }
    });
}

fn header(name: &str, value: &str, code: &mut Code) {
    let name = text(name);
    code.line(format!(
        "[request setValue:{value} forHTTPHeaderField:{name}];"
    ));
}

fn build(request: &SnippetRequest, code: &mut Code) {
    let url = text(&strict_url(&request.url));
    code.line(format!("NSURL *url = [NSURL URLWithString:{url}];"));
    code.line("NSMutableURLRequest *request = [NSMutableURLRequest requestWithURL:url];");
    code.line(format!("request.HTTPMethod = {};", text(&request.method)));
    for (name, value) in &request.headers {
        header(name, &text(value), code);
    }
    if let Some(login) = &request.login {
        let pair = data(&login.pair(), code);
        code.line(format!(
            "NSString *login = [{pair} base64EncodedStringWithOptions:0];"
        ));
        let value = "[@\"Basic \" stringByAppendingString:login]";
        header("Authorization", value, code);
    }
    if request.timeout_ms > 0 {
        let seconds = f64::from(request.timeout_ms) / 1000.0;
        code.line(format!("request.timeoutInterval = {seconds};"));
    }
    match &request.body {
        SnippetBody::None => {}
        SnippetBody::Text(body) => {
            let body = data(body, code);
            code.line(format!("request.HTTPBody = {body};"));
        }
        SnippetBody::Form(fields) => {
            let body = data(&form::encoded(fields), code);
            code.line(format!("request.HTTPBody = {body};"));
        }
        SnippetBody::File(path) => {
            let path = text(path);
            code.line(format!(
                "request.HTTPBody = [NSData dataWithContentsOfFile:{path}];"
            ));
        }
        SnippetBody::Multipart(parts) => {
            let form = form::multipart(parts);
            header("Content-Type", &text(&form.content_type), code);
            code.blank();
            code.line("NSMutableData *body = [NSMutableData data];");
            for segment in &form.segments {
                let piece = match segment {
                    Segment::Text(value) => data(value, code),
                    Segment::File(path) => {
                        format!("[NSData dataWithContentsOfFile:{}]", text(path))
                    }
                };
                code.line(format!("[body appendData:{piece}];"));
            }
            code.line("request.HTTPBody = body;");
        }
    }
}
