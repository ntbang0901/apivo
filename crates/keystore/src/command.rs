//! Lệnh ngoài do người dùng gõ. Tách thành từng đối số trước rồi mới thay `{name}`, không qua shell, nên
//! tên có ký tự gì cũng chỉ là một đối số.

use serde_json::Value;

use crate::{
    CommandStore as Config, Keeper, Place, Reach, Sessions, Store, Trouble, TroubleKind,
    keeper::Fetched, process::Run, value::extract,
};

pub(crate) const NAME: &str = "{name}";

/// Tách dòng lệnh theo dấu cách, hiểu dấu nháy đơn, nháy kép và `\`. Không mở rộng gì cả.
pub(crate) fn split(line: &str) -> Result<Vec<String>, Trouble> {
    let mut words = vec![];
    let mut word: Option<String> = None;
    let mut quote = None;
    let mut letters = line.chars();
    while let Some(letter) = letters.next() {
        match (letter, quote) {
            (close, Some(open)) if close == open => quote = None,
            ('\\', None) => {
                let next = letters.next().unwrap_or('\\');
                word.get_or_insert_default().push(next);
            }
            ('\\', Some('"')) => match letters.next() {
                Some(next @ ('"' | '\\')) => word.get_or_insert_default().push(next),
                next => {
                    let word = word.get_or_insert_default();
                    word.push('\\');
                    word.extend(next);
                }
            },
            ('"' | '\'', None) => {
                quote = Some(letter);
                word.get_or_insert_default();
            }
            (space, None) if space.is_whitespace() => words.extend(word.take()),
            (other, _) => word.get_or_insert_default().push(other),
        }
    }
    if quote.is_some() {
        return Err(Trouble::other("dòng lệnh còn dấu nháy chưa đóng"));
    }
    words.extend(word);
    match words.first() {
        Some(program) if !program.contains(NAME) && !program.is_empty() => Ok(words),
        _ => Err(Trouble::other(
            "dòng lệnh phải bắt đầu bằng tên chương trình, không phải chỗ điền",
        )),
    }
}

/// Dòng lệnh đã tách được và có chỗ `{name}`.
pub fn check_line(line: &str) -> Result<Vec<String>, Trouble> {
    let words = split(line)?;
    if !words.iter().skip(1).any(|word| word.contains(NAME)) {
        return Err(Trouble::other(
            "dòng lệnh chưa có chỗ {name} để đặt chỗ lấy vào",
        ));
    }
    Ok(words)
}

pub(crate) async fn read(
    keeper: &Keeper,
    store: &Store,
    config: &Config,
    place: &Place,
    sessions: &dyn Sessions,
) -> Result<Fetched, Trouble> {
    let name = place.path.as_str();
    // Chương trình sẽ hiểu nó là một cờ, ví dụ đổi file cấu hình.
    if name.starts_with('-') {
        return Err(Trouble::other("chỗ lấy không được bắt đầu bằng dấu -"));
    }
    let words = check_line(&config.line)?;
    let Some((program, args)) = words.split_first() else {
        return Err(Trouble::other("chưa gõ dòng lệnh"));
    };
    let args: Vec<String> = args.iter().map(|arg| arg.replace(NAME, name)).collect();
    let run = Run {
        program,
        args: &args,
        env: &[],
        without: &[],
        what: format!("{program} ({name})"),
    };
    let output = keeper.run(store, run, sessions).await?;
    if output.code != Some(0) {
        let why = match output.stderr.as_str() {
            "" => String::new(),
            text => format!(": {text}"),
        };
        return Err(Trouble::other(format!(
            "lệnh thoát với mã {}{why}",
            output.code.unwrap_or(-1)
        )));
    }
    let mut text = String::from_utf8(output.stdout)
        .map_err(|_| Trouble::other("lệnh in ra dữ liệu không phải chữ"))?;
    if text.ends_with('\n') {
        text.pop();
        if text.ends_with('\r') {
            text.pop();
        }
    }
    let field = config.field.trim();
    if !field.is_empty() {
        text = extract(&Value::String(text), Some(field))?;
    }
    if text.is_empty() {
        return Err(Trouble::missing("lệnh chạy xong nhưng không in ra gì"));
    }
    Ok(Fetched::plain(Value::String(text)))
}

/// Không chạy lệnh, vì chưa có tên nào để thử.
pub(crate) fn check(keeper: &Keeper, config: &Config) -> Result<Reach, Trouble> {
    let words = split(&config.line)?;
    let program = words.first().map(String::as_str).unwrap_or_default();
    let found = crate::locate(program, &(keeper.search_path)(false)).ok_or_else(|| {
        Trouble::new(
            TroubleKind::NoTool,
            format!("không tìm thấy lệnh \"{program}\" trên máy này"),
        )
    })?;
    Ok(Reach {
        signed_in: true,
        detail: format!("Đã thấy lệnh {}", found.display()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_like_a_shell_without_expanding_anything() {
        let words = split(r#"security find -s "{name} của tôi" -w 'a b' c\ d "" $HOME"#).unwrap();
        assert_eq!(
            words,
            [
                "security",
                "find",
                "-s",
                "{name} của tôi",
                "-w",
                "a b",
                "c d",
                "",
                "$HOME"
            ]
        );
        assert!(split("a 'b").is_err());
        assert!(split("{name} a").is_err());
        assert!(split("   ").is_err());
    }
}
