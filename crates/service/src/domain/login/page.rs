//! Trang trình duyệt hiện sau khi đăng nhập. Không tải gì từ nơi khác.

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

/// Gửi phần sau dấu # về app bằng POST, để token không nằm lại trong lịch sử trình duyệt.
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

/// Lời báo lỗi mang chữ của server, nên không được chạy như HTML.
fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn pick<'a>(english: bool, vi: &'a str, en: &'a str) -> &'a str {
    if english { en } else { vi }
}

pub(super) fn done(english: bool) -> String {
    let title = pick(english, "Đăng nhập xong", "Signed in");
    let text = pick(
        english,
        "s1post đã nhận được token. Bạn có thể đóng trang này.",
        "s1post has the token. You can close this page.",
    );
    page(english, title, text, "")
}

pub(super) fn failed(english: bool, refusal: &Refusal) -> String {
    let title = pick(english, "Chưa lấy được token", "No token yet");
    let next = if refusal.still_waiting {
        pick(
            english,
            "s1post vẫn đang chờ đăng nhập.",
            "s1post is still waiting for the sign-in.",
        )
    } else {
        pick(
            english,
            "Quay lại s1post để xem chi tiết.",
            "Go back to s1post for the details.",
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
        "Quay lại s1post và bấm lấy token lại.",
        "Go back to s1post and get the token again.",
    );
    page(english, title, text, "")
}

pub(super) fn other(english: bool) -> String {
    let title = pick(english, "Không có gì ở đây", "Nothing here");
    let text = pick(
        english,
        "Cổng này chỉ dùng để s1post nhận câu trả lời đăng nhập.",
        "s1post only uses this port to receive the sign-in answer.",
    );
    page(english, title, text, "")
}

/// Hiện khi trang được mở mà chưa thấy câu trả lời ở phần app đọc được.
pub(super) fn forward(english: bool) -> String {
    let title = pick(
        english,
        "Đang nhận câu trả lời đăng nhập",
        "Receiving the sign-in answer",
    );
    let text = pick(
        english,
        "Nếu trang này đứng yên thì địa chỉ không mang mã đăng nhập. Hãy đăng nhập lại từ s1post.",
        "If this page does not change, the address carries no sign-in code. Sign in again from s1post.",
    );
    page(english, title, text, FORWARD)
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
