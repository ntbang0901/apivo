//! Đọc JSONPath và XPath của công cụ cũ thành các bước mà script đi theo được. Phần nào không hiểu thì
//! trả về `None`, để ghi lại cho người dùng thay vì đoán.

use serde_json::{Value, json};

#[derive(Debug, PartialEq)]
pub enum JsonStep {
    Key(String),
    Index(i64),
    All,
    /// Tìm khóa này ở mọi cấp bên dưới.
    Deep(String),
    /// Phần tử có trường này, và nếu có thì so với giá trị.
    Where(String, Option<(bool, String)>),
}

impl JsonStep {
    pub fn to_json(&self) -> Value {
        match self {
            Self::Key(name) => json!(["key", name]),
            Self::Index(index) => json!(["key", index]),
            Self::All => json!(["all"]),
            Self::Deep(name) => json!(["deep", name]),
            Self::Where(name, None) => json!(["where", name]),
            Self::Where(name, Some((equal, value))) => {
                json!(["where", name, if *equal { "==" } else { "!=" }, value])
            }
        }
    }
}

pub fn json_path(path: &str) -> Option<Vec<JsonStep>> {
    let mut rest = path.trim().strip_prefix('$')?;
    let mut steps = vec![];
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("..") {
            let (name, after) = word(after)?;
            steps.push(JsonStep::Deep(name));
            rest = after;
        } else if let Some(after) = rest.strip_prefix('.') {
            if let Some(after) = after.strip_prefix('*') {
                steps.push(JsonStep::All);
                rest = after;
                continue;
            }
            let (name, after) = word(after)?;
            steps.push(JsonStep::Key(name));
            rest = after;
        } else {
            let inside = rest.strip_prefix('[')?;
            let end = closing(inside)?;
            steps.push(bracket(inside[..end].trim())?);
            rest = &inside[end + 1..];
        }
    }
    Some(steps)
}

fn word(text: &str) -> Option<(String, &str)> {
    let end = text.find(['.', '[']).unwrap_or(text.len());
    let (name, rest) = text.split_at(end);
    let is_name = !name.is_empty() && !name.contains([' ', '(', ')', ']', '?']);
    is_name.then(|| (name.to_owned(), rest))
}

/// Vị trí của `]` đóng, bỏ qua chữ trong dấu nháy.
fn closing(text: &str) -> Option<usize> {
    let mut quote = None;
    let mut depth = 0;
    for (at, letter) in text.char_indices() {
        match (quote, letter) {
            (Some(open), letter) if letter == open => quote = None,
            (Some(_), _) => {}
            (None, '\'' | '"') => quote = Some(letter),
            (None, '[') => depth += 1,
            (None, ']') if depth == 0 => return Some(at),
            (None, ']') => depth -= 1,
            _ => {}
        }
    }
    None
}

fn quoted(text: &str) -> Option<&str> {
    let quote = text.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
    text.strip_prefix(quote)?.strip_suffix(quote)
}

fn bracket(inside: &str) -> Option<JsonStep> {
    if inside == "*" {
        return Some(JsonStep::All);
    }
    if let Some(name) = quoted(inside) {
        return Some(JsonStep::Key(name.to_owned()));
    }
    if let Ok(index) = inside.parse() {
        return Some(JsonStep::Index(index));
    }
    // `?(@.name=='x')`
    let condition = inside.strip_prefix("?(")?.strip_suffix(')')?.trim();
    let field = condition.strip_prefix("@.")?;
    let (field, test) = match field.split_once("==") {
        Some((field, value)) => (field, Some((true, value))),
        None => match field.split_once("!=") {
            Some((field, value)) => (field, Some((false, value))),
            None => (field, None),
        },
    };
    let field = field.trim();
    if field.contains(['.', ' ', '&', '|', '<', '>']) {
        return None;
    }
    let test = match test {
        None => None,
        Some((equal, value)) => {
            let value = value.trim();
            let plain = quoted(value).or_else(|| {
                let is_literal =
                    value.parse::<f64>().is_ok() || matches!(value, "true" | "false" | "null");
                is_literal.then_some(value)
            })?;
            Some((equal, plain.to_owned()))
        }
    };
    Some(JsonStep::Where(field.to_owned(), test))
}

#[derive(Debug, PartialEq)]
pub enum XPathResult {
    /// Chữ của các nút tìm được.
    Values,
    Count,
    Exists,
}

#[derive(Debug, PartialEq)]
pub struct XPath {
    pub steps: Value,
    pub result: XPathResult,
    /// `//total > 10`: cả biểu thức là đúng hay sai. Toán tử viết theo JavaScript.
    pub compare: Option<(&'static str, Value)>,
}

pub fn xpath(path: &str) -> Option<XPath> {
    let mut path = path.trim();
    // Khai báo không gian tên chỉ để đặt tiền tố, mà tiền tố bị bỏ qua khi tìm.
    while path.starts_with("declare ") {
        let end = path.find(';')?;
        path = path[end + 1..].trim_start();
    }
    let (path, compare) = comparison(path)?;
    let mut path = path;
    let mut result = XPathResult::Values;
    for (function, kind) in [
        ("count", XPathResult::Count),
        ("exists", XPathResult::Exists),
        ("boolean", XPathResult::Exists),
        ("string", XPathResult::Values),
        ("data", XPathResult::Values),
    ] {
        if let Some(inside) = path
            .strip_prefix(function)
            .and_then(|rest| rest.trim_start().strip_prefix('('))
            .and_then(|rest| rest.strip_suffix(')'))
        {
            path = inside.trim();
            result = kind;
            break;
        }
    }
    let steps = location(path)?;
    Some(XPath {
        steps: Value::Array(steps),
        result,
        compare,
    })
}

type Comparison = Option<(&'static str, Value)>;

/// Tách phép so sánh đứng ngoài cùng của một biểu thức.
fn comparison(path: &str) -> Option<(&str, Comparison)> {
    let mut depth = 0;
    let mut quote = None;
    for (at, letter) in path.char_indices() {
        match (quote, letter) {
            (Some(open), letter) if letter == open => quote = None,
            (Some(_), _) => {}
            (None, '\'' | '"') => quote = Some(letter),
            (None, '[' | '(') => depth += 1,
            (None, ']' | ')') => depth -= 1,
            (None, '=' | '!' | '<' | '>') if depth == 0 => {
                let rest = &path[at..];
                let (written, operator) = [
                    (">=", ">="),
                    ("<=", "<="),
                    ("!=", "!=="),
                    (">", ">"),
                    ("<", "<"),
                    ("=", "==="),
                ]
                .into_iter()
                .find(|(written, _)| rest.starts_with(written))?;
                let right = rest[written.len()..].trim();
                let value = match quoted(right) {
                    Some(text) => json!(text),
                    None => json!(right.parse::<f64>().ok()?),
                };
                return Some((path[..at].trim_end(), Some((operator, value))));
            }
            _ => {}
        }
    }
    Some((path, None))
}

fn location(path: &str) -> Option<Vec<Value>> {
    let mut rest = path;
    let mut steps = vec![];
    while !rest.is_empty() {
        let axis = if let Some(after) = rest.strip_prefix("//") {
            rest = after;
            "//"
        } else {
            rest = rest.strip_prefix('/').unwrap_or(rest);
            "/"
        };
        let mut end = rest.len();
        let mut depth = 0;
        let mut quote = None;
        for (at, letter) in rest.char_indices() {
            match (quote, letter) {
                (Some(open), letter) if letter == open => quote = None,
                (Some(_), _) => {}
                (None, '\'' | '"') => quote = Some(letter),
                (None, '[') => depth += 1,
                (None, ']') => depth -= 1,
                (None, '/') if depth == 0 => {
                    end = at;
                    break;
                }
                _ => {}
            }
        }
        let (step, after) = rest.split_at(end);
        rest = after;
        let (name, predicates) = step.split_at(step.find('[').unwrap_or(step.len()));
        let name = name.trim();
        if name == "text()" && predicates.is_empty() && rest.is_empty() {
            break;
        }
        if let Some(attribute) = name.strip_prefix('@') {
            let attribute = plain_name(attribute)?;
            if !rest.is_empty() || !predicates.is_empty() {
                return None;
            }
            steps.push(json!(["@", attribute]));
            break;
        }
        let mut one = vec![json!(axis), json!(plain_name(name)?)];
        let mut predicates = predicates;
        while let Some(inside) = predicates.strip_prefix('[') {
            let close = closing(inside)?;
            one.push(predicate(inside[..close].trim())?);
            predicates = inside[close + 1..].trim_start();
        }
        steps.push(Value::Array(one));
    }
    (!steps.is_empty()).then_some(steps)
}

/// Tên không kèm tiền tố không gian tên.
fn plain_name(name: &str) -> Option<&str> {
    // `trục::tên` là cách đi trong cây mà script không làm theo được.
    if name.contains("::") {
        return None;
    }
    let name = name.rsplit(':').next()?.trim();
    let fits = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-' | '.');
    (name == "*" || (!name.is_empty() && name.chars().all(fits))).then_some(name)
}

/// `[2]`, `[@id='1']` hay `[name='An']`.
fn predicate(inside: &str) -> Option<Value> {
    if let Ok(index) = inside.parse::<u32>() {
        return Some(json!(index));
    }
    let (left, right) = inside.split_once('=')?;
    let left = left.trim();
    let left = left.strip_suffix("/text()").unwrap_or(left);
    let name = match left.strip_prefix('@') {
        Some(attribute) => format!("@{}", plain_name(attribute)?),
        // Chữ của chính nút đang xét.
        None if left == "text()" || left == "." => ".".to_owned(),
        None => plain_name(left)?.to_owned(),
    };
    let right = right.trim();
    let value = quoted(right).or_else(|| right.parse::<f64>().is_ok().then_some(right))?;
    Some(json!([name, value]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_paths_become_steps() {
        use JsonStep::{All, Deep, Index, Key, Where};
        let key = |name: &str| Key(name.into());
        assert_eq!(json_path("$"), Some(vec![]));
        assert_eq!(
            json_path("$.a['b c'][0][*].d..e"),
            Some(vec![
                key("a"),
                key("b c"),
                Index(0),
                All,
                key("d"),
                Deep("e".into())
            ])
        );
        assert_eq!(
            json_path("$.items[?(@.name=='An ]')].id"),
            Some(vec![
                key("items"),
                Where("name".into(), Some((true, "An ]".into()))),
                key("id")
            ])
        );
        assert_eq!(json_path("$[-1]"), Some(vec![Index(-1)]));
        for bad in ["a.b", "$.a.length()", "$[1:3]", "$[?(@.a>1)]", "$."] {
            assert_eq!(json_path(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_comparison_is_told_apart_from_the_path() {
        let found = xpath("count(//a/b[@c='>']) >= 10").unwrap();
        assert_eq!(found.result, XPathResult::Count);
        assert_eq!(found.compare, Some((">=", json!(10.0))));
        assert_eq!(found.steps, json!([["//", "a"], ["/", "b", ["@c", ">"]]]));
        let found = xpath("//name[text()='A'] != 'B'").unwrap();
        assert_eq!(found.compare, Some(("!==", json!("B"))));
        assert_eq!(found.steps, json!([["//", "name", [".", "A"]]]));
        assert_eq!(xpath("//a > //b"), None);
    }

    #[test]
    fn simple_xpaths_become_steps() {
        let steps = |path: &str| xpath(path).map(|found| (found.steps, found.result));
        assert_eq!(
            steps("declare namespace ns1='urn:x/y'; //ns1:login[1]/return/text()"),
            Some((
                json!([["//", "login", 1], ["/", "return"]]),
                XPathResult::Values
            ))
        );
        assert_eq!(
            steps("count( /a:r//b[@id='x/1'][name/text()='An'] )"),
            Some((
                json!([["/", "r"], ["//", "b", ["@id", "x/1"], ["name", "An"]]]),
                XPathResult::Count
            ))
        );
        assert_eq!(
            steps("exists(//*/@href)"),
            Some((json!([["//", "*"], ["@", "href"]]), XPathResult::Exists))
        );
        for bad in [
            "",
            "sum(//a)",
            "//a[last()]",
            "//a/following-sibling::b",
            "for $x in //a return $x",
        ] {
            assert_eq!(steps(bad), None, "{bad}");
        }
    }
}
