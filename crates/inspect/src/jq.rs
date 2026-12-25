//! Lọc JSON bằng jq.

use std::time::Duration;

use jaq_core::{
    Compiler, Ctx, Vars, compile, data,
    load::{
        Arena, File, Lexer, Loader, Parser, lex,
        parse::{self, BinaryOp, Def, Pattern, Term},
    },
    native,
    ops::Math,
    path, unwrap_valr,
};
use jaq_json::{Val, read};

use crate::{
    BadExpression, Filtered,
    guard::{self, Stopped, stop},
};

const PROGRAM: &str = "s1post_program";
// Dấu chấm than không viết được trong tên của jq, nên các tên này không trùng với tên nào.
const TICK: &str = "!tick";
const TICK_RESULT: &str = "$!tick";
const FITS: &str = "!fits";

/// Chuỗi hay danh sách lớn hơn mức này gần như chắc chắn là do một vòng lặp nhân đôi.
const LONGEST_TEXT: usize = 128 * 1024 * 1024;
const LONGEST_LIST: usize = 20_000_000;
const MOST_OUTPUT: usize = 128 * 1024 * 1024;

type Data = data::JustLut<Val>;
type Program<'s> = Term<&'s str>;

/// Mỗi kết quả nằm trên một dòng, như khi chạy `jq -c`.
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
    let modules = Loader::new(standard.chain([whole]).map(watched))
        .load(&arena, main)
        .map_err(|_| Stopped::Broken)?;
    let watchers = [
        native::run::<Data>((TICK, native::v(0), |cv| {
            guard::tick();
            native::bome(Ok(cv.1))
        })),
        native::run::<Data>((FITS, native::v(0), |cv| {
            check_size(&cv.1);
            native::bome(Ok(cv.1))
        })),
    ];
    let functions = jaq_core::funs()
        .chain(jaq_std::funs())
        .chain(jaq_json::funs())
        .chain(watchers);
    let compiled = Compiler::default()
        .with_funs(functions)
        .compile(modules)
        .map_err(|errors| unknown_name(program, errors))?;
    let input = read::parse_single(text.as_bytes())
        .map_err(|_| BadExpression::new("nội dung này không phải là JSON nên không lọc được"))?;

    let ctx = Ctx::<Data>::new(&compiled.lut, Vars::new([]));
    let mut found = Filtered {
        text: String::new(),
        count: 0,
        origins: None,
    };
    for result in compiled.id.run((ctx, input)).map(unwrap_valr) {
        guard::tick();
        let value = result.map_err(|error| BadExpression::new(format!("jq báo: {error}")))?;
        if found.count > 0 {
            found.text.push('\n');
        }
        found.text.push_str(&value.to_string());
        found.count += 1;
        if found.text.len() > MOST_OUTPUT {
            stop(Stopped::TooBig);
        }
    }
    Ok(found)
}

/// Để ghép được với chương trình của người dùng, vốn không sống mãi như các hàm có sẵn.
fn shorter<'s>(def: Def<&'static str>) -> Def<&'s str> {
    def
}

fn check_size(value: &Val) {
    let is_big = match value {
        Val::TStr(text) | Val::BStr(text) => text.len() > LONGEST_TEXT,
        Val::Arr(list) => list.len() > LONGEST_LIST,
        _ => false,
    };
    if is_big {
        stop(Stopped::TooBig);
    }
    guard::tick();
}

/// Vòng lặp trong jq chỉ có hai đường: hàm gọi lại chính nó, và `range` không có điểm cuối. Chèn một
/// bước kiểm tra vào cả hai thì chương trình nào cũng dừng được.
fn watched(def: Def<&str>) -> Def<&str> {
    let Def { name, args, body } = def;
    let tick = Box::new(Term::Call(TICK, vec![]));
    // Dạng `… as $x | thân` không chen vào đường dẫn mà thân hàm trỏ tới, nên `del`, `|=` vẫn chạy.
    let bind = BinaryOp::Pipe(Some(Pattern::Var(TICK_RESULT)));
    let body = Term::BinOp(tick, bind, Box::new(watch(body)));
    Def { name, args, body }
}

fn then<'s>(term: Program<'s>, step: &'s str) -> Program<'s> {
    let step = Box::new(Term::Call(step, vec![]));
    Term::BinOp(Box::new(term), BinaryOp::Pipe(None), step)
}

fn watch<'s>(term: Program<'s>) -> Program<'s> {
    let boxed = |term: Box<Program<'s>>| Box::new(watch(*term));
    let all = |terms: Vec<Program<'s>>| terms.into_iter().map(watch).collect::<Vec<_>>();
    match term {
        Term::Def(defs, rest) => Term::Def(defs.into_iter().map(watched).collect(), boxed(rest)),
        Term::Call("range", args) => then(Term::Call("range", all(args)), TICK),
        Term::Call(name, args) => Term::Call(name, all(args)),
        Term::BinOp(left, BinaryOp::Math(op @ (Math::Add | Math::Mul)), right) => {
            let sum = Term::BinOp(boxed(left), BinaryOp::Math(op), boxed(right));
            then(sum, FITS)
        }
        Term::BinOp(left, op, right) => Term::BinOp(boxed(left), op, boxed(right)),
        Term::Arr(inner) => Term::Arr(inner.map(boxed)),
        Term::Obj(pairs) => {
            let pair = |(key, value): (_, Option<_>)| (watch(key), value.map(watch));
            Term::Obj(pairs.into_iter().map(pair).collect())
        }
        Term::Str(format, parts) => {
            let part = |part| match part {
                lex::StrPart::Term(term) => lex::StrPart::Term(watch(term)),
                other => other,
            };
            Term::Str(format, parts.into_iter().map(part).collect())
        }
        Term::Neg(inner) => Term::Neg(boxed(inner)),
        Term::Label(name, inner) => Term::Label(name, boxed(inner)),
        Term::Fold(name, from, pattern, args) => Term::Fold(name, boxed(from), pattern, all(args)),
        Term::TryCatch(body, catch) => Term::TryCatch(boxed(body), catch.map(boxed)),
        Term::IfThenElse(cases, otherwise) => {
            let case = |(when, then)| (watch(when), watch(then));
            Term::IfThenElse(cases.into_iter().map(case).collect(), otherwise.map(boxed))
        }
        Term::Path(from, path::Path(parts)) => {
            let part = |(part, opt)| {
                let part = match part {
                    path::Part::Index(index) => path::Part::Index(watch(index)),
                    path::Part::Range(from, to) => {
                        path::Part::Range(from.map(watch), to.map(watch))
                    }
                };
                (part, opt)
            };
            Term::Path(
                boxed(from),
                path::Path(parts.into_iter().map(part).collect()),
            )
        }
        Term::Id | Term::Recurse | Term::Num(_) | Term::Break(_) | Term::Var(_) => term,
    }
}

fn parse(program: &str) -> Result<Program<'_>, BadExpression> {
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
