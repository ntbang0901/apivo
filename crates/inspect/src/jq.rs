//! Lọc JSON bằng jq.

mod watch;

use std::{
    fmt::{self, Write},
    time::Duration,
};

use jaq_core::{
    Compiler, Ctx, Exn, Vars, compile, data,
    load::{
        Arena, File, Lexer, Loader, Parser, lex,
        parse::{self, Def, Term},
    },
};
use jaq_json::{Val, read};

use crate::{
    BadExpression, Filtered,
    guard::{self, Stopped, stop},
    json,
};

const PROGRAM: &str = "s1post_program";
const MOST_OUTPUT: usize = 128 * 1024 * 1024;

type Data = data::JustLut<Val>;

/// Mỗi kết quả nằm trên một dòng, như khi chạy `jq -c`. Nhiều giá trị nối nhau thì lọc lần lượt từng giá
/// trị.
pub fn filter(text: &str, program: &str, limit: Duration) -> Result<Filtered, BadExpression> {
    guard::within(limit, || run(text, program))?
}

fn run(text: &str, program: &str) -> Result<Filtered, BadExpression> {
    let whole = Def {
        name: PROGRAM,
        args: vec![],
        body: parse(program)?,
    };
    let standard = jaq_core::defs()
        .chain(jaq_std::defs())
        .chain(jaq_json::defs())
        .map(shorter);
    let arena = Arena::default();
    let main = File {
        code: PROGRAM,
        path: (),
    };
    let modules = Loader::new(standard.chain([whole]).map(watch::watched))
        .load(&arena, main)
        .map_err(|_| Stopped::Broken)?;
    let functions = jaq_core::funs()
        .chain(jaq_std::funs())
        .chain(jaq_json::funs())
        .chain(watch::functions());
    let compiled = Compiler::default()
        .with_funs(functions)
        .compile(modules)
        .map_err(|errors| unknown_name(program, errors))?;
    if json::is_deeper_than(text, json::DEEPEST) {
        return Err(BadExpression::too_deep());
    }

    let mut out = Output::default();
    let mut count = 0;
    for input in read::parse_many(text.as_bytes()) {
        let input = input.map_err(|_| {
            BadExpression::new("nội dung này không phải là JSON nên không lọc được")
        })?;
        let ctx = Ctx::<Data>::new(&compiled.lut, Vars::new([]));
        for result in compiled.id.run((ctx, input)) {
            guard::tick();
            let value = result.map_err(failure)?;
            if count > 0 {
                out.0.push('\n');
            }
            count += 1;
            write!(out, "{value}").map_err(|_| Stopped::Broken)?;
        }
    }
    Ok(Filtered {
        text: out.0,
        count,
        origins: None,
    })
}

/// Một giá trị nhỏ trong bộ nhớ có thể trỏ tới cùng một chỗ rất nhiều lần, nên phải canh trong lúc viết.
#[derive(Default)]
struct Output(String);

impl Write for Output {
    fn write_str(&mut self, part: &str) -> fmt::Result {
        guard::tick();
        if self.0.len() + part.len() > MOST_OUTPUT {
            stop(Stopped::TooBig);
        }
        self.0.push_str(part);
        Ok(())
    }
}

fn failure(error: Exn<'_, Val>) -> BadExpression {
    // Hàm có sẵn của thư viện để đổi lỗi này sẽ tắt cả app khi chương trình gọi `halt`.
    let Ok(error) = error.get_err() else {
        return BadExpression::new("không dùng được halt ở đây; hãy dùng empty để bỏ kết quả");
    };
    let mut message = Excerpt::default();
    let _ = write!(message, "{error}");
    BadExpression::new(format!("jq báo: {}", message.finish()))
}

/// Lời báo của jq chép nguyên cả giá trị gây lỗi, có khi là cả response. Chỉ giữ phần đầu và phần cuối.
#[derive(Default)]
struct Excerpt {
    head: String,
    tail: String,
    is_cut: bool,
}

impl Excerpt {
    const SIDE: usize = 120;

    fn finish(self) -> String {
        let gap = if self.is_cut { "…" } else { "" };
        format!("{}{gap}{}", self.head, self.tail)
    }
}

impl Write for Excerpt {
    fn write_str(&mut self, part: &str) -> fmt::Result {
        guard::tick();
        for letter in part.chars() {
            if self.head.chars().count() < Self::SIDE && self.tail.is_empty() {
                self.head.push(letter);
            } else {
                self.tail.push(letter);
            }
        }
        let last = self.tail.char_indices().rev().nth(Self::SIDE - 1);
        if let Some((start @ 1.., _)) = last {
            self.tail.drain(..start);
            self.is_cut = true;
        }
        Ok(())
    }
}

/// Để ghép được với chương trình của người dùng, vốn không sống mãi như các hàm có sẵn.
fn shorter<'s>(def: Def<&'static str>) -> Def<&'s str> {
    def
}

fn parse(program: &str) -> Result<Term<&str>, BadExpression> {
    let tokens = Lexer::new(program).lex().map_err(|errors| {
        let Some((expected, rest)) = errors.into_iter().next() else {
            return BadExpression::new("không đọc được biểu thức này");
        };
        let message = match expected {
            lex::Expect::Delim("(") => "thiếu dấu ) ở đây",
            lex::Expect::Delim("[") => "thiếu dấu ] ở đây",
            lex::Expect::Delim("{") => "thiếu dấu } ở đây",
            lex::Expect::Delim(_) => "thiếu dấu nháy đóng ở đây",
            lex::Expect::Digit => "thiếu chữ số",
            lex::Expect::Ident => "thiếu tên",
            lex::Expect::Escape | lex::Expect::Unicode => "viết sai ký tự đặc biệt trong chuỗi",
            _ => "không hiểu ký tự này",
        };
        BadExpression::at(program, offset(program, rest), message)
    })?;
    Parser::new(&tokens)
        .parse(|parser| parser.term())
        .map_err(|errors| {
            let Some((expected, found)) = errors.into_iter().next() else {
                return BadExpression::new("không đọc được biểu thức này");
            };
            let at = offset(program, lex::Token::opt_as_str(found, program));
            let message = match expected {
                parse::Expect::Just(word) => format!("cần có {word} ở đây"),
                parse::Expect::ElseOrEnd => "cần có else hoặc end ở đây".into(),
                parse::Expect::Key | parse::Expect::Ident | parse::Expect::Var => {
                    "thiếu tên ở đây".into()
                }
                parse::Expect::Nothing => "không hiểu phần từ đây trở đi".into(),
                _ if at == program.len() => "biểu thức này còn thiếu phần sau".into(),
                _ => "không hiểu chỗ này".into(),
            };
            BadExpression::at(program, at, message)
        })
}

fn unknown_name(program: &str, errors: compile::Errors<&str, ()>) -> BadExpression {
    let mut all = errors.into_iter().flat_map(|(_, errors)| errors);
    let Some((name, kind)) = all.next() else {
        return Stopped::Broken.into();
    };
    let what = match kind {
        compile::Undefined::Var => "biến",
        compile::Undefined::Label => "nhãn",
        _ => "hàm",
    };
    let message = format!("jq không có {what} {name} với số tham số này");
    BadExpression::at(program, offset(program, name), message)
}

/// `part` là một đoạn của `whole`. Đoạn lấy từ nơi khác được coi là nằm ở cuối.
fn offset(whole: &str, part: &str) -> usize {
    let start = (part.as_ptr() as usize).wrapping_sub(whole.as_ptr() as usize);
    if whole.is_char_boundary(start) {
        start
    } else {
        whole.len()
    }
}
