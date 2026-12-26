/// Cách viết SQL của từng loại CSDL.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialect {
    Sqlite,
    Postgres,
    MySql,
    SqlServer,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenKind {
    Word,
    Number,
    /// Chuỗi trong nháy đơn, hoặc `$tag$…$tag$`.
    Text,
    /// Tên trong `"…"`, `` `…` `` hay `[…]`.
    Name,
    Comment,
    /// `{{x}}` đứng ngoài mọi dấu nháy.
    Variable,
    /// `?`, `?1`, `$1`.
    Placeholder,
    Semicolon,
    Space,
    Punct,
}

/// Vị trí tính bằng byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub start: usize,
    pub end: usize,
}

pub fn scan(sql: &str, dialect: Dialect) -> Vec<Token> {
    let mut tokens = vec![];
    let mut start = 0;
    while start < sql.len() {
        let (kind, length) = next(&sql[start..], dialect);
        tokens.push(Token {
            kind,
            start,
            end: start + length,
        });
        start += length;
    }
    tokens
}

fn next(rest: &str, dialect: Dialect) -> (TokenKind, usize) {
    let first = rest.chars().next().unwrap_or_default();
    let second = rest[first.len_utf8()..].chars().next();
    let run = |keep: fn(char) -> bool| rest.find(|c| !keep(c)).unwrap_or(rest.len());
    match first {
        c if c.is_whitespace() => (TokenKind::Space, run(char::is_whitespace)),
        '-' if second == Some('-') => (TokenKind::Comment, line(rest)),
        '#' if dialect == Dialect::MySql => (TokenKind::Comment, line(rest)),
        '/' if second == Some('*') => (TokenKind::Comment, block(rest, dialect)),
        '\'' => (
            TokenKind::Text,
            quoted(rest, '\'', dialect == Dialect::MySql),
        ),
        '"' => (TokenKind::Name, quoted(rest, '"', false)),
        '`' => (TokenKind::Name, quoted(rest, '`', false)),
        '[' if dialect != Dialect::Postgres => (TokenKind::Name, quoted(rest, ']', false)),
        '{' if second == Some('{') => match rest.find("}}") {
            Some(end) => (TokenKind::Variable, end + 2),
            None => (TokenKind::Punct, 1),
        },
        '?' => (
            TokenKind::Placeholder,
            1 + rest[1..]
                .find(|c: char| !c.is_ascii_digit())
                .unwrap_or(rest.len() - 1),
        ),
        '$' if second.is_some_and(|c| c.is_ascii_digit()) => (
            TokenKind::Placeholder,
            1 + rest[1..]
                .find(|c: char| !c.is_ascii_digit())
                .unwrap_or(rest.len() - 1),
        ),
        '$' if dialect == Dialect::Postgres => match dollar(rest) {
            Some(length) => (TokenKind::Text, length),
            None => (TokenKind::Punct, 1),
        },
        ';' => (TokenKind::Semicolon, 1),
        c if c.is_ascii_digit() => (
            TokenKind::Number,
            run(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_'),
        ),
        c if c.is_alphabetic() || c == '_' => (
            TokenKind::Word,
            run(|c| c.is_alphanumeric() || c == '_' || c == '$' || is_mark(c)),
        ),
        c => (TokenKind::Punct, c.len_utf8()),
    }
}

/// Dấu thanh viết rời, như trong chữ Việt gõ kiểu tổ hợp.
fn is_mark(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36f}')
}

fn line(rest: &str) -> usize {
    rest.find('\n').unwrap_or(rest.len())
}

fn block(rest: &str, dialect: Dialect) -> usize {
    let mut depth = 0;
    let mut at = 0;
    while at < rest.len() {
        let here = &rest[at..];
        if here.starts_with("/*") && (depth == 0 || dialect == Dialect::Postgres) {
            depth += 1;
            at += 2;
        } else if here.starts_with("*/") {
            depth -= 1;
            at += 2;
            if depth == 0 {
                return at;
            }
        } else {
            at += here.chars().next().map_or(1, char::len_utf8);
        }
    }
    rest.len()
}

/// Độ dài tới hết dấu đóng. Hai dấu đóng liền nhau là một dấu trong chữ. Thiếu dấu đóng thì lấy
/// hết phần còn lại để CSDL báo lỗi.
fn quoted(rest: &str, close: char, backslash: bool) -> usize {
    let mut chars = rest.char_indices().skip(1).peekable();
    while let Some((at, c)) = chars.next() {
        if backslash && c == '\\' {
            chars.next();
        } else if c == close {
            if chars.peek().is_some_and(|(_, next)| *next == close) {
                chars.next();
            } else {
                return at + c.len_utf8();
            }
        }
    }
    rest.len()
}

fn dollar(rest: &str) -> Option<usize> {
    let tag_end = rest[1..].find('$')? + 2;
    let tag = &rest[..tag_end];
    let inside = &tag[1..tag.len() - 1];
    if !inside.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return None;
    }
    let close = rest[tag_end..].find(tag);
    Some(close.map_or(rest.len(), |at| tag_end + at + tag_end))
}

/// Chữ của một tên, đã bỏ dấu nháy bao ngoài.
fn plain(sql: &str, token: Token) -> Option<String> {
    let text = &sql[token.start..token.end];
    match token.kind {
        TokenKind::Word => Some(text.to_owned()),
        TokenKind::Name => {
            let close = if text.starts_with('[') {
                ']'
            } else {
                text.chars().next()?
            };
            let inside = text.get(1..)?.strip_suffix(close)?;
            Some(inside.replace(&format!("{close}{close}"), &close.to_string()))
        }
        _ => None,
    }
}

/// Những tên trong `names` có xuất hiện trong câu, không kể hoa thường.
pub fn mentioned<'a>(sql: &str, names: impl Iterator<Item = &'a str>) -> Vec<usize> {
    let used: std::collections::HashSet<String> = scan(sql, Dialect::Sqlite)
        .into_iter()
        .filter_map(|token| plain(sql, token))
        .map(|name| name.to_lowercase())
        .collect();
    names
        .enumerate()
        .filter(|(_, name)| used.contains(&name.to_lowercase()))
        .map(|(at, _)| at)
        .collect()
}

const AFTER_TABLES: &[&str] = &[
    "except",
    "group",
    "having",
    "intersect",
    "limit",
    "order",
    "select",
    "union",
    "where",
    "window",
];

/// Đổi tên bảng ở những chỗ nó đứng như một bảng: sau `FROM`, `JOIN`, dấu phẩy trong danh sách
/// bảng, hoặc trước dấu chấm. Cột, bí danh và bảng `WITH` trùng tên với nó được giữ nguyên.
pub fn rename(sql: &str, old: &str, new: &str) -> String {
    let tokens = scan(sql, Dialect::Sqlite);
    let words: Vec<Token> = tokens
        .into_iter()
        .filter(|token| !matches!(token.kind, TokenKind::Space | TokenKind::Comment))
        .collect();
    let text = |token: &Token| sql[token.start..token.end].to_lowercase();
    let old = old.to_lowercase();
    let written = if new
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && new.starts_with(|c: char| c.is_ascii_lowercase() || c == '_')
        && !super::reserved(new)
    {
        new.to_owned()
    } else {
        super::quote_name(new)
    };
    let next = |at: usize| words.get(at + 1).map(&text);
    // `tên AS (` hay `tên (cột, cột) AS (` ngay sau `WITH` hoặc dấu phẩy.
    let defines = |at: usize| {
        let mut rest = at + 1;
        if next(at).as_deref() == Some("(") {
            let end = words[rest..].iter().position(|one| text(one) == ")");
            rest += end.map_or(words.len(), |end| end + 1);
        }
        words.get(rest).is_some_and(|one| text(one) == "as")
    };
    let mut listing = vec![false];
    let mut tables = vec![];
    let mut qualifiers = vec![];
    let mut is_alias = false;
    for (at, token) in words.iter().enumerate() {
        let word = text(token);
        match word.as_str() {
            // `FROM (a JOIN b)` vẫn là danh sách bảng, `FROM (SELECT …)` thì không.
            "(" => {
                let query = matches!(next(at).as_deref(), Some("select" | "with" | "values"));
                let opens = at.checked_sub(1).map(|at| text(&words[at]));
                let table = matches!(opens.as_deref(), Some("from" | "join" | "," | "("));
                listing.push(table && !query && listing.last() == Some(&true));
            }
            ")" if listing.len() > 1 => drop(listing.pop()),
            "from" | "join" => set_top(&mut listing, true),
            word if AFTER_TABLES.contains(&word) => set_top(&mut listing, false),
            _ => {}
        }
        if plain(sql, *token).is_none_or(|name| name.to_lowercase() != old) {
            continue;
        }
        let among_tables = listing.last() == Some(&true);
        let before = at.checked_sub(1).map(|at| &words[at]);
        match before.map(&text).as_deref() {
            Some("from" | "join") => tables.push(*token),
            Some("," | "(") if among_tables => tables.push(*token),
            Some("with" | "recursive" | ",") if defines(at) => return sql.to_owned(),
            _ if next(at).as_deref() == Some(".") => qualifiers.push(*token),
            Some("as" | ")") if among_tables => is_alias = true,
            Some(word) if among_tables && !super::reserved(word) => {
                is_alias |= before.is_some_and(|token| plain(sql, *token).is_some());
            }
            _ => {}
        }
    }
    if !is_alias {
        tables.extend(qualifiers);
        tables.sort_by_key(|token| token.start);
    }
    let mut out = String::new();
    let mut kept = 0;
    for token in tables {
        out.push_str(&sql[kept..token.start]);
        out.push_str(&written);
        kept = token.end;
    }
    out.push_str(&sql[kept..]);
    out
}

fn set_top(listing: &mut [bool], value: bool) {
    if let Some(top) = listing.last_mut() {
        *top = value;
    }
}
