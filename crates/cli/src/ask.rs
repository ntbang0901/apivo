//! Hỏi người đang ngồi trước terminal. Bí mật thì chỉ hiện dấu sao.

use std::{
    fs::File,
    io::{self, BufRead, BufReader, IsTerminal, Read, Write},
    process::{Command, Stdio},
};

#[derive(Debug, PartialEq, Eq)]
pub enum Answer {
    Typed(String),
    /// Bấm Ctrl-C hoặc Ctrl-D.
    Cancelled,
    /// Không có ai ngồi trước terminal, ví dụ khi chạy trong CI.
    Nobody,
}

pub async fn hidden(prompt: &str) -> Answer {
    if !io::stderr().is_terminal() {
        return Answer::Nobody;
    }
    let Some(terminal) = Quiet::start() else {
        return Answer::Nobody;
    };
    let Ok(keys) = terminal.keys.try_clone() else {
        return Answer::Nobody;
    };
    show(prompt);
    let keys = BufReader::new(keys).bytes().map_while(Result::ok);
    let typed = tokio::task::spawn_blocking(|| read(keys, show));
    let typed = typed.await.ok().flatten();
    // Lần chạy hết giờ trong lúc đang hỏi thì hàm này bị bỏ ngang, nên trả terminal về như cũ là việc
    // của `Drop`.
    drop(terminal);
    typed.map_or(Answer::Cancelled, Answer::Typed)
}

/// Hỏi một dòng chữ không cần che.
pub async fn line(prompt: &str) -> Answer {
    if !io::stderr().is_terminal() {
        return Answer::Nobody;
    }
    let Ok(keys) = File::open("/dev/tty") else {
        return Answer::Nobody;
    };
    show(prompt);
    let typed = tokio::task::spawn_blocking(|| {
        let mut text = String::new();
        let read = BufReader::new(keys).read_line(&mut text);
        read.is_ok_and(|bytes| bytes > 0)
            .then(|| text.trim_end_matches(['\r', '\n']).to_owned())
    });
    typed
        .await
        .ok()
        .flatten()
        .map_or(Answer::Cancelled, Answer::Typed)
}

pub fn show(text: &str) {
    let mut out = io::stderr();
    let _ = out.write_all(text.as_bytes()).and_then(|()| out.flush());
}

/// Terminal đang đưa từng phím và không tự hiện chữ. Ctrl-C lúc này cũng chỉ là một phím: nếu nó dừng
/// chương trình ngay thì terminal của người dùng ở lại trong trạng thái không hiện chữ.
struct Quiet {
    keys: File,
    before: String,
}

impl Quiet {
    /// Hỏi thẳng terminal, vì stdin có thể đang mang dữ liệu khác. `None` khi không có terminal.
    fn start() -> Option<Self> {
        let keys = File::open("/dev/tty").ok()?;
        let before = stty(&keys, &["-g"])?;
        let quiet = Self { keys, before };
        let flags = ["-echo", "-icanon", "-isig", "min", "1", "time", "0"];
        stty(&quiet.keys, &flags).map(|_| quiet)
    }
}

impl Drop for Quiet {
    fn drop(&mut self) {
        stty(&self.keys, &[self.before.trim()]);
        show("\n");
    }
}

fn stty(terminal: &File, args: &[&str]) -> Option<String> {
    let output = Command::new("stty")
        .args(args)
        .stdin(Stdio::from(terminal.try_clone().ok()?))
        .stderr(Stdio::null())
        .output()
        .ok()?;
    output.status.success().then_some(())?;
    String::from_utf8(output.stdout).ok()
}

/// Đọc tới Enter. `None` khi người dùng thôi.
fn read(mut keys: impl Iterator<Item = u8>, show: impl Fn(&str)) -> Option<String> {
    const ESCAPE: u8 = 0x1b;
    let mut typed: Vec<u8> = vec![];
    loop {
        match keys.next()? {
            b'\r' | b'\n' => return String::from_utf8(typed).ok(),
            0x03 | 0x04 => return None,
            0x08 | 0x7f => {
                // Một chữ có dấu chiếm nhiều byte.
                while typed.pop_if(|byte| *byte & 0xc0 == 0x80).is_some() {}
                if typed.pop().is_some() {
                    show("\x08 \x08");
                }
            }
            // Phím mũi tên và các phím chức năng.
            ESCAPE => {
                if matches!(keys.next()?, b'[' | b'O') {
                    while !(0x40..=0x7e).contains(&keys.next()?) {}
                }
            }
            byte if byte < 0x20 => {}
            byte => {
                typed.push(byte);
                if byte & 0xc0 != 0x80 {
                    show("*");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    #[test]
    fn typing_is_shown_only_as_stars() {
        for (keys, typed, shown) in [
            ("mật1\r", Some("mật1"), "****"),
            ("ạ\u{7f}b\n", Some("b"), "*\x08 \x08*"),
            ("\u{7f}a\r", Some("a"), "*"),
            ("a\x1b[D\x1b[3~b\r", Some("ab"), "**"),
            ("\r", Some(""), ""),
            ("ab\x03", None, "**"),
            ("ab", None, "**"),
        ] {
            let seen = RefCell::new(String::new());
            let read = read(keys.bytes(), |text| seen.borrow_mut().push_str(text));
            assert_eq!(read.as_deref(), typed, "{keys:?}");
            assert_eq!(seen.into_inner(), shown, "{keys:?}");
        }
    }
}
