//! The page the browser shows after signing in. Loads nothing from elsewhere.

use s1post_core::APP_NAME;

use super::Refusal;

const FRAME: &str = r#"<!doctype html>
<html lang="{lang}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'">
<title>{title}</title>
<style>
:root{color-scheme:light dark}
body{margin:0;min-height:100vh;display:grid;place-items:center;font:16px/1.5 system-ui,sans-serif;
background:light-dark(#f6f6f7,#1b1c1f);color:light-dark(#1d1e21,#e9eaec)}
main{max-width:460px;padding:32px}h1{font-size:20px;margin:0 0 8px}p{margin:0;overflow-wrap:anywhere;
color:light-dark(#55585f,#aeb1b8)}
</style></head><body><main><h1 id="title">{title}</h1><p id="text">{text}</p></main>{script}</body></html>"#;

/// Posts the part after # to the app, so the token does not stay in browser history.
const FORWARD: &str = r#"<script>
const rest = location.hash.slice(1);
if (rest) {
  history.replaceState(null, '', location.pathname);
  fetch(location.pathname, { method: 'POST', body: rest })
    .then((answer) => answer.text())
    .then((html) => {
      const page = new DOMParser().parseFromString(html, 'text/html');
      for (const id of ['title', 'text'])
        document.getElementById(id).textContent = page.getElementById(id).textContent;
      document.title = page.title;
    });
}
</script>"#;

fn page(english: bool, title: &str, text: &str, script: &str) -> String {
    FRAME
        .replace("{lang}", if english { "en" } else { "vi" })
        .replace("{script}", script)
        .replace("{title}", &escape(title))
        .replace("{text}", &escape(text))
}

/// Error messages carry server text, so it must not run as HTML.
fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn pick<T>(english: bool, vi: T, en: T) -> T {
    if english { en } else { vi }
}

pub(super) fn done(english: bool) -> String {
    let title = pick(english, "Đăng nhập xong", "Signed in");
    let text = pick(
        english,
        format!("{APP_NAME} đã nhận được token. Bạn có thể đóng trang này."),
        format!("{APP_NAME} has the token. You can close this page."),
    );
    page(english, title, &text, "")
}

pub(super) fn failed(english: bool, refusal: &Refusal) -> String {
    let title = pick(english, "Chưa lấy được token", "No token yet");
    let next = if refusal.still_waiting {
        pick(
            english,
            format!("{APP_NAME} vẫn đang chờ đăng nhập."),
            format!("{APP_NAME} is still waiting for the sign-in."),
        )
    } else {
        pick(
            english,
            format!("Quay lại {APP_NAME} để xem chi tiết."),
            format!("Go back to {APP_NAME} for the details."),
        )
    };
    let reason = refusal.reason.trim_end_matches('.');
    page(english, title, &format!("{}. {next}", capital(reason)), "")
}

fn capital(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters).collect()
}

pub(super) fn over(english: bool) -> String {
    let title = pick(
        english,
        "Lần đăng nhập này đã kết thúc",
        "This sign-in is over",
    );
    let text = pick(
        english,
        format!("Quay lại {APP_NAME} và bấm lấy token lại."),
        format!("Go back to {APP_NAME} and get the token again."),
    );
    page(english, title, &text, "")
}

pub(super) fn other(english: bool) -> String {
    let title = pick(english, "Không có gì ở đây", "Nothing here");
    let text = pick(
        english,
        format!("Cổng này chỉ dùng để {APP_NAME} nhận câu trả lời đăng nhập."),
        format!("{APP_NAME} only uses this port to receive the sign-in response."),
    );
    page(english, title, &text, "")
}

/// Shown when the page opens without an answer in a part the app can read.
pub(super) fn forward(english: bool) -> String {
    let title = pick(
        english,
        "Đang nhận câu trả lời đăng nhập",
        "Receiving the sign-in response",
    );
    let text = pick(
        english,
        format!(
            "Nếu trang này đứng yên thì địa chỉ không mang mã đăng nhập. Hãy đăng nhập lại từ {APP_NAME}."
        ),
        format!(
            "If this page does not change, the URL has no sign-in code. Sign in again from \
             {APP_NAME}."
        ),
    );
    page(english, title, &text, FORWARD)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_from_the_server_never_run_as_html() {
        let refusal = Refusal {
            reason: "lỗi <script>alert(1)</script>. ".into(),
            still_waiting: false,
        };
        let html = failed(false, &refusal);
        assert!(html.contains("Lỗi &lt;script&gt;"), "{html}");
        assert!(!html.contains("<script>"));
    }
}
