//! Biểu thức lọc của `s1post search --filter`, ví dụ `method IN (POST, PUT) AND tag != cũ`.

use crate::fail::Fail;

use super::find::folded;

#[derive(Debug, PartialEq)]
pub enum Filter {
    All(Vec<Filter>),
    Any(Vec<Filter>),
    Is {
        field: String,
        test: Test,
        values: Vec<String>,
        not: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Test {
    Equals,
    Contains,
}

#[derive(Debug, PartialEq)]
enum Token {
    Word(String),
    Quoted(String),
    Sign(&'static str),
}

fn tokens(text: &str) -> Result<Vec<Token>, Fail> {
    let mut found = vec![];
    let mut chars = text.chars().peekable();
    while let Some(next) = chars.next() {
        match next {
            ' ' | '\t' | '\n' => {}
            '(' => found.push(Token::Sign("(")),
            ')' => found.push(Token::Sign(")")),
            ',' => found.push(Token::Sign(",")),
            '=' => found.push(Token::Sign("=")),
            '~' => found.push(Token::Sign("~")),
            '!' => match chars.next() {
                Some('=') => found.push(Token::Sign("!=")),
                Some('~') => found.push(Token::Sign("!~")),
                _ => return Err(wrong("sau \"!\" phải là = hoặc ~")),
            },
            '"' | '\'' => {
                let mut word = String::new();
                loop {
                    match chars.next() {
                        Some(end) if end == next => break,
                        Some(other) => word.push(other),
                        None => return Err(wrong("thiếu dấu nháy đóng")),
                    }
                }
                found.push(Token::Quoted(word));
            }
            other => {
                let mut word = other.to_string();
                while let Some(more) =
                    chars.next_if(|c| !c.is_whitespace() && !"(),=~!\"'".contains(*c))
                {
                    word.push(more);
                }
                found.push(Token::Word(word));
            }
        }
    }
    Ok(found)
}

fn wrong(why: &str) -> Fail {
    Fail::usage(format!(
        "biểu thức lọc sai: {why}. Ví dụ: method IN (POST, PUT) AND name ~ đơn"
    ))
}

struct Reader {
    tokens: Vec<Token>,
    at: usize,
}

impl Reader {
    fn word(&self) -> Option<&str> {
        match self.tokens.get(self.at) {
            Some(Token::Word(word)) => Some(word),
            _ => None,
        }
    }

    fn keyword(&mut self, wanted: &str) -> bool {
        let found = self
            .word()
            .is_some_and(|word| word.eq_ignore_ascii_case(wanted));
        self.at += usize::from(found);
        found
    }

    fn sign(&mut self, wanted: &str) -> bool {
        let found = matches!(self.tokens.get(self.at), Some(Token::Sign(sign)) if *sign == wanted);
        self.at += usize::from(found);
        found
    }

    fn value(&mut self) -> Result<String, Fail> {
        let value = match self.tokens.get(self.at) {
            Some(Token::Word(word) | Token::Quoted(word)) => word.clone(),
            _ => return Err(wrong("thiếu giá trị")),
        };
        self.at += 1;
        Ok(value)
    }

    fn any(&mut self, fields: &[&str]) -> Result<Filter, Fail> {
        let mut all = vec![self.all(fields)?];
        while self.keyword("or") {
            all.push(self.all(fields)?);
        }
        Ok(one_or(all, Filter::Any))
    }

    fn all(&mut self, fields: &[&str]) -> Result<Filter, Fail> {
        let mut all = vec![self.condition(fields)?];
        while self.keyword("and") {
            all.push(self.condition(fields)?);
        }
        Ok(one_or(all, Filter::All))
    }

    fn condition(&mut self, fields: &[&str]) -> Result<Filter, Fail> {
        if self.sign("(") {
            let inside = self.any(fields)?;
            if !self.sign(")") {
                return Err(wrong("thiếu dấu )"));
            }
            return Ok(inside);
        }
        let field = self.value()?.to_lowercase();
        if !fields.contains(&field.as_str()) {
            return Err(wrong(&format!(
                "không có trường \"{field}\", chỉ có {}",
                fields.join(", ")
            )));
        }
        let mut not = self.keyword("not");
        let (test, values) = if self.keyword("in") {
            if !self.sign("(") {
                return Err(wrong("sau IN phải là danh sách trong ngoặc"));
            }
            let mut values = vec![self.value()?];
            while self.sign(",") {
                values.push(self.value()?);
            }
            if !self.sign(")") {
                return Err(wrong("thiếu dấu )"));
            }
            (Test::Equals, values)
        } else {
            let test = if self.sign("=") {
                Test::Equals
            } else if self.sign("~") {
                Test::Contains
            } else if self.sign("!=") {
                not = true;
                Test::Equals
            } else if self.sign("!~") {
                not = true;
                Test::Contains
            } else {
                return Err(wrong(&format!(
                    "sau \"{field}\" phải là =, !=, ~, !~ hoặc IN"
                )));
            };
            (test, vec![self.value()?])
        };
        Ok(Filter::Is {
            field,
            test,
            values,
            not,
        })
    }
}

fn one_or(mut all: Vec<Filter>, many: fn(Vec<Filter>) -> Filter) -> Filter {
    match all.len() {
        1 => all.remove(0),
        _ => many(all),
    }
}

impl Filter {
    pub fn read(text: &str, fields: &[&str]) -> Result<Self, Fail> {
        let mut reader = Reader {
            tokens: tokens(text)?,
            at: 0,
        };
        let filter = reader.any(fields)?;
        match reader.at == reader.tokens.len() {
            true => Ok(filter),
            false => Err(wrong("thừa chữ ở cuối, nối hai điều kiện bằng AND hoặc OR")),
        }
    }

    /// `values` trả về mọi giá trị của một trường, ví dụ mọi nhãn. Khớp khi có một giá trị khớp.
    pub fn matches(&self, values: &dyn Fn(&str) -> Vec<String>) -> bool {
        match self {
            Self::All(all) => all.iter().all(|one| one.matches(values)),
            Self::Any(any) => any.iter().any(|one| one.matches(values)),
            Self::Is {
                field,
                test,
                values: wanted,
                not,
            } => {
                let own: Vec<String> = values(field).iter().map(|value| folded(value)).collect();
                let found = wanted.iter().map(|value| folded(value)).any(|wanted| {
                    own.iter().any(|own| match test {
                        Test::Equals => *own == wanted,
                        Test::Contains => own.contains(&wanted),
                    })
                });
                found != *not
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIELDS: [&str; 3] = ["method", "tag", "name"];

    fn yes(text: &str) -> bool {
        let filter = Filter::read(text, &FIELDS).unwrap();
        filter.matches(&|field| match field {
            "method" => vec!["POST".to_owned()],
            "tag" => vec!["đơn".to_owned(), "Mới".to_owned()],
            _ => vec!["Tạo đơn".to_owned()],
        })
    }

    #[test]
    fn conditions_combine() {
        assert!(yes("method = post") && yes("method IN (GET, POST) AND name ~ 'o đơn'"));
        assert!(yes("tag = mới AND (method = GET OR name ~ tạo)"));
        assert!(!yes("tag != đơn") && yes("tag NOT IN (cũ) and name !~ xóa"));
    }

    #[test]
    fn mistakes_say_what_is_expected() {
        for text in [
            "",
            "màu = đỏ",
            "method",
            "method IN GET",
            "name = 'a",
            "method = GET name = b",
            "(tag = a",
        ] {
            let error = Filter::read(text, &FIELDS).unwrap_err();
            assert!(error.message.starts_with("biểu thức lọc sai"), "{text}");
        }
    }
}
