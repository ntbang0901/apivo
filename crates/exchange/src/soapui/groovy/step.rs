//! Script của bước sinh dữ liệu. Chỉ nhận vài đoạn chép đi chép lại trong project thật: chuỗi ngẫu
//! nhiên, UUID và ngày giờ. Đoạn khác trả về `None` để người dùng điền, không đoán.

use serde_json::Value;

/// Hàm sinh chuỗi ngẫu nhiên, đúng từng chữ như trên diễn đàn mà ai cũng chép.
const RANDOM_TEXT: &str = "def generator = { String alphabet, int n ->
    new Random().with {
        (1..n).collect { alphabet[ nextInt( alphabet.length() ) ] }.join()
    }
}";
const LONGEST_TEXT: usize = 1000;

/// Biểu thức JavaScript cho cùng giá trị.
pub fn value(code: &str) -> Option<String> {
    let lines: Vec<String> = code
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .filter(|line| {
            !["import ", "log.info", "//"]
                .iter()
                .any(|skip| line.starts_with(skip))
        })
        .map(|line| compact(line.trim_end_matches(';')))
        .collect();
    let code = lines.join(";");
    random_text(&code)
        .or_else(|| uuid(&lines))
        .or_else(|| date(&lines))
        .or_else(|| clock(&code))
}

/// Giờ hiện tại tính bằng mili giây, viết thẳng hay bọc trong một closure.
fn clock(code: &str) -> Option<String> {
    let code = code.strip_prefix("return").unwrap_or(code);
    let wrapped = "defgenerator={;longdate=System.currentTimeMillis();};generator()";
    (code == "System.currentTimeMillis()" || code == wrapped).then(|| "Date.now()".to_owned())
}

/// Bỏ khoảng trắng ngoài chuỗi.
fn compact(line: &str) -> String {
    let mut quote = None;
    line.chars()
        .filter(|&letter| {
            match quote {
                Some(open) if letter == open => quote = None,
                None if matches!(letter, '\'' | '"') => quote = Some(letter),
                _ => {}
            }
            quote.is_some() || !letter.is_whitespace()
        })
        .collect()
}

/// Chuỗi viết sẵn ở đầu `code`, và phần còn lại. Chuỗi có nội suy hay ký tự thoát thì không nhận.
fn literal(code: &str) -> Option<(&str, &str)> {
    let open = code.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
    let (inside, rest) = code[1..].split_once(open)?;
    let interpolated = open == '"' && inside.contains('$');
    (!interpolated && !inside.contains('\\')).then_some((inside, rest))
}

fn quoted(text: &str) -> String {
    Value::String(text.to_owned()).to_string()
}

/// `'QE_' + generator( (('A'..'Z')+('0'..'9')).join(), 9 )`.
fn random_text(code: &str) -> Option<String> {
    let function: String = RANDOM_TEXT
        .lines()
        .map(str::trim)
        .map(compact)
        .collect::<Vec<_>>()
        .join(";");
    let rest = code.strip_prefix(&function)?.strip_prefix(';')?;
    let mut rest = rest.strip_prefix("return").unwrap_or(rest);
    let mut parts = vec![];
    loop {
        if let Some((text, after)) = literal(rest) {
            parts.push(quoted(text));
            rest = after;
        } else {
            let (alphabet, after) = rest.strip_prefix("generator(")?.split_once(".join(),")?;
            let (length, after) = after.split_once(')')?;
            let length: usize = length.parse().ok().filter(|&n| n <= LONGEST_TEXT)?;
            let mut letters = String::new();
            for range in alphabet.split('+') {
                let range = range.trim_matches(['(', ')']);
                let range = range.strip_prefix('\'')?.strip_suffix('\'')?;
                let (from, to) = range.split_once("'..'")?;
                let (&[from], &[to]) = (from.as_bytes(), to.as_bytes()) else {
                    return None;
                };
                letters.extend((from..=to).map(char::from));
            }
            if letters.is_empty() {
                return None;
            }
            parts.push(format!(
                "Array.from({{ length: {length} }}, () => {}[Math.floor(Math.random() * {})]).join(\"\")",
                quoted(&letters),
                letters.len()
            ));
            rest = after;
        }
        if rest.is_empty() {
            return Some(parts.join(" + "));
        }
        rest = rest.strip_prefix('+')?;
    }
}

/// `uuid = randomUUID() as String`, có thể đổi hoa thường rồi trả về.
fn uuid(lines: &[String]) -> Option<String> {
    let is_new = |call: &str| {
        let call = call.strip_suffix("asString").unwrap_or(call);
        let call = call.strip_suffix(".toString()").unwrap_or(call);
        [
            "randomUUID()",
            "UUID.randomUUID()",
            "java.util.UUID.randomUUID()",
        ]
        .contains(&call)
    };
    let mut value = "pm.variables.replaceIn(\"{{$randomUUID}}\")".to_owned();
    if let [only] = lines {
        return is_new(only.strip_prefix("return")?).then_some(value);
    }
    let (last, body) = lines.split_last()?;
    let (first, changes) = body.split_first()?;
    let name = last.strip_prefix("return")?;
    let (declared, call) = first.split_once('=')?;
    if declared.strip_prefix("def").unwrap_or(declared) != name || !is_new(call) {
        return None;
    }
    for change in changes {
        let method = change.strip_prefix(&format!("{name}={name}."))?;
        if !["toUpperCase()", "toLowerCase()"].contains(&method) {
            return None;
        }
        value = format!("{value}.{method}");
    }
    Some(value)
}

/// `def f = new SimpleDateFormat("yyyy-MM-dd")` rồi `return f.format(new Date())`.
fn date(mut lines: &[String]) -> Option<String> {
    let variable = |name: &'static str, line: &str| {
        let found = line.strip_suffix(name)?;
        Some(found.strip_prefix("def").unwrap_or(found).to_owned())
    };
    // Có đoạn giữ giờ hiện tại vào một biến trước khi định dạng.
    let now = lines.first().and_then(|line| variable("=newDate()", line));
    if now.is_some() {
        lines = &lines[1..];
    }
    let [declare, give] = lines else {
        return None;
    };
    let (name, format) = declare.split_once("=new")?;
    let name = name.strip_prefix("def").unwrap_or(name);
    let format = format.strip_prefix("java.text.").unwrap_or(format);
    let (pattern, rest) = literal(format.strip_prefix("SimpleDateFormat(")?)?;
    let argument = give
        .strip_prefix("return")
        .unwrap_or(give)
        .strip_prefix(name)?
        .strip_prefix(".format(")?;
    let after = argument
        .strip_prefix("newDate())")
        .or_else(|| argument.strip_prefix(now.as_deref()?)?.strip_prefix(')'))?;
    if rest != ")" {
        return None;
    }
    let mut value = format!("((now) => {})(new Date())", date_parts(pattern)?);
    if !after.is_empty() {
        let (text, rest) = literal(after.strip_prefix('+')?)?;
        if !rest.is_empty() {
            return None;
        }
        value = format!("{value} + {}", quoted(text));
    }
    Some(value)
}

/// Mẫu của `SimpleDateFormat`, chỉ các phần bằng số.
fn date_parts(pattern: &str) -> Option<String> {
    let mut parts = vec![];
    let mut text = String::new();
    let mut letters = pattern.chars().peekable();
    while let Some(letter) = letters.next() {
        if letter == '\'' {
            let mut inside: String = letters.by_ref().take_while(|&c| c != '\'').collect();
            if inside.is_empty() {
                inside.push('\'');
            }
            text.push_str(&inside);
            continue;
        }
        if !letter.is_ascii_alphabetic() {
            text.push(letter);
            continue;
        }
        let mut width = 1;
        while letters.next_if_eq(&letter).is_some() {
            width += 1;
        }
        let number = match (letter, width) {
            ('y', 2) => "now.getFullYear() % 100",
            ('y', _) => "now.getFullYear()",
            ('M', 1 | 2) => "now.getMonth() + 1",
            ('d', _) => "now.getDate()",
            ('H', _) => "now.getHours()",
            ('m', _) => "now.getMinutes()",
            ('s', _) => "now.getSeconds()",
            ('S', _) => "now.getMilliseconds()",
            _ => return None,
        };
        if !text.is_empty() {
            parts.push(quoted(&std::mem::take(&mut text)));
        }
        parts.push(format!("String({number}).padStart({width}, \"0\")"));
    }
    if !text.is_empty() {
        parts.push(quoted(&text));
    }
    (!parts.is_empty()).then(|| parts.join(" + "))
}

#[cfg(test)]
mod tests {
    use super::value;

    #[test]
    fn a_uuid_returned_on_one_line_is_known() {
        for code in [
            "return java.util.UUID.randomUUID()",
            "return UUID.randomUUID().toString();",
        ] {
            assert!(value(code).is_some(), "{code}");
        }
        assert_eq!(value("return context.expand('x')"), None);
    }
}
