use super::scan::{Dialect, Token, TokenKind, scan};
use crate::{Cell, Trouble, kinds::number};

/// Câu đã đổi mọi chỗ điền thành `?1`, `?2`…
#[derive(Clone, Debug)]
pub struct Bound {
    pub sql: String,
    pub params: Vec<Cell>,
    /// Từng khúc: (chỗ bắt đầu mới, dài mới, chỗ bắt đầu cũ, dài cũ), tính bằng byte.
    pieces: Vec<(usize, usize, usize, usize)>,
}

impl Bound {
    /// Vị trí ký tự trong câu người dùng gõ, từ vị trí byte trong câu đã đổi.
    pub fn original(&self, at: usize, typed: &str) -> usize {
        let byte = self
            .pieces
            .iter()
            .find(|(new, length, ..)| at < new + length)
            .map_or(typed.len(), |&(new, length, old, old_length)| {
                if length == old_length {
                    old + at.saturating_sub(new)
                } else {
                    old
                }
            });
        typed.get(..byte).map_or(0, |head| head.chars().count())
    }
}

/// Giá trị của một biến theo tên.
type Variable<'a> = dyn Fn(&str) -> Option<String> + 'a;

/// Số tham số `?` hay `$1` mà câu cần.
pub fn placeholders(sql: &str, dialect: Dialect) -> Result<usize, Trouble> {
    let mut plain = 0;
    let mut numbered = 0;
    for token in scan(sql, dialect) {
        if token.kind != TokenKind::Placeholder {
            continue;
        }
        match sql[token.start + 1..token.end].parse::<usize>() {
            Ok(number @ 1..=999) => numbered = numbered.max(number),
            Ok(_) => return Err(Trouble::sql("số của tham số phải từ 1 tới 999")),
            Err(_) => plain += 1,
        }
    }
    if plain > 0 && numbered > 0 {
        return Err(Trouble::sql(
            "một câu chỉ dùng một kiểu tham số: `?` hoặc `$1`",
        ));
    }
    Ok(plain.max(numbered))
}

/// `{{x}}` ngoài nháy thành tham số, nên giá trị có dấu nháy hay `; DROP` vẫn chỉ là giá trị. Trong
/// nháy thì thay vào chữ và thoát dấu nháy. `values` là các tham số người dùng đưa.
pub fn bind(
    sql: &str,
    values: &[Cell],
    variable: &Variable<'_>,
    dialect: Dialect,
) -> Result<Bound, Trouble> {
    filled(sql, values, Some(variable), dialect)
}

/// Như [`bind`] cho câu viết trong script: `{{x}}` không được thay, vì script tự có biến để đưa qua `?`.
pub fn bind_as_written(sql: &str, values: &[Cell], dialect: Dialect) -> Result<Bound, Trouble> {
    filled(sql, values, None, dialect)
}

fn filled(
    sql: &str,
    values: &[Cell],
    variable: Option<&Variable<'_>>,
    dialect: Dialect,
) -> Result<Bound, Trouble> {
    let wanted = placeholders(sql, dialect)?;
    if wanted != values.len() {
        let given = values.len();
        return Err(Trouble::sql(if given < wanted {
            format!("câu này cần {wanted} tham số, mới có {given}")
        } else {
            format!("câu này cần {wanted} tham số, mà đưa tới {given}")
        }));
    }
    let resolve = |name: &str| {
        let name = name.trim();
        let Some(variable) = variable else {
            return Err(Trouble::sql(format!(
                "SQL trong script không thay biến, hãy đưa giá trị của {name} qua tham số ?"
            )));
        };
        variable(name).ok_or_else(|| {
            Trouble::sql(match name.strip_prefix("vault:") {
                Some(_) => "SQL không đọc thẳng từ két. Hãy tạo biến bí mật trong environment lấy giá \
                            trị từ mục đó, rồi viết tên biến"
                    .into(),
                None => format!("không có biến nào tên {name}"),
            })
        })
    };
    let mut bound = Bound {
        sql: String::new(),
        params: values.to_vec(),
        pieces: vec![],
    };
    let mut seen = 0;
    for token in scan(sql, dialect) {
        let text = &sql[token.start..token.end];
        let new = match token.kind {
            TokenKind::Placeholder => match text[1..].parse::<usize>() {
                Ok(number) => format!("?{number}"),
                Err(_) => {
                    seen += 1;
                    format!("?{seen}")
                }
            },
            TokenKind::Variable => {
                let value = resolve(&text[2..text.len() - 2])?;
                let cell = number(&value).unwrap_or(Cell::Text(value));
                bound.params.push(cell);
                format!("?{}", bound.params.len())
            }
            TokenKind::Text | TokenKind::Name if variable.is_some() && text.contains("{{") => {
                inside(token, text, &resolve)?
            }
            _ => text.to_owned(),
        };
        bound
            .pieces
            .push((bound.sql.len(), new.len(), token.start, text.len()));
        bound.sql.push_str(&new);
    }
    Ok(bound)
}

fn inside(
    token: Token,
    text: &str,
    resolve: &dyn Fn(&str) -> Result<String, Trouble>,
) -> Result<String, Trouble> {
    let close = match text.chars().next() {
        Some('[') => ']',
        Some(open) => open,
        None => return Ok(String::new()),
    };
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("{{") {
        let Some(length) = rest[start..].find("}}") else {
            break;
        };
        let value = resolve(&rest[start + 2..start + length])?;
        out.push_str(&rest[..start]);
        if close == '$' {
            // Chuỗi `$tag$` không có cách thoát, nên giá trị chứa dấu `$` có thể đóng chuỗi sớm.
            if value.contains('$') {
                return Err(Trouble::sql(
                    "giá trị của biến có dấu $, không đặt được trong chuỗi $$",
                ));
            }
            out.push_str(&value);
        } else {
            out.push_str(&value.replace(close, &format!("{close}{close}")));
        }
        rest = &rest[start + length + 2..];
    }
    out.push_str(rest);
    debug_assert!(matches!(token.kind, TokenKind::Text | TokenKind::Name));
    Ok(out)
}
