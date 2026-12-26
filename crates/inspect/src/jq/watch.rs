//! Chèn các bước kiểm tra vào chương trình jq, để chương trình nào cũng dừng được và không chiếm hết bộ
//! nhớ của máy.

use std::cell::Cell;

use jaq_core::{
    data,
    load::{
        lex,
        parse::{BinaryOp, Def, Pattern, Term},
    },
    native::{self, Fun},
    ops::Math,
    path,
};
use jaq_json::Val;

use crate::guard::{self, Stopped, stop};

// Dấu chấm than không viết được trong tên của jq, nên các tên này không trùng với tên nào.
const TICK: &str = "!tick";
const TICK_RESULT: &str = "$!tick";
const COUNTED: &str = "!counted";
const FITS: &str = "!fits";
const TIMES: &str = "!times";
const RIGHT: &str = "$!right";

/// Chuỗi hay danh sách lớn hơn mức này gần như chắc chắn là do một vòng lặp nhân đôi.
const LONGEST_TEXT: usize = 128 * 1024 * 1024;
const LONGEST_LIST: usize = 20_000_000;
/// Sâu hơn nữa thì riêng việc bỏ giá trị đi cũng làm tràn stack.
const DEEPEST: usize = 5000;

type Program<'s> = Term<&'s str>;

/// Các bước được chèn vào.
pub(super) fn functions() -> [Fun<data::JustLut<Val>>; 4] {
    [
        native::run((TICK, native::v(0), |cv| {
            guard::tick();
            native::bome(Ok(cv.1))
        })),
        native::run((COUNTED, native::v(0), |cv| {
            guard::made(LONGEST_LIST);
            native::bome(Ok(cv.1))
        })),
        native::run((FITS, native::v(0), |cv| {
            check_size(&cv.1);
            native::bome(Ok(cv.1))
        })),
        native::run((TIMES, native::v(2), |mut cv| {
            let right = cv.0.pop_var();
            let left = cv.0.pop_var();
            // Phải hỏi trước khi nhân: nhân một chữ với một nghìn tỉ là hết bộ nhớ ngay trong một bước.
            check_repeat(&left, &right);
            check_repeat(&right, &left);
            native::bome(left * right)
        })),
    ]
}

fn check_repeat(text: &Val, times: &Val) {
    if let (Val::TStr(text) | Val::BStr(text), Val::Num(times)) = (text, times) {
        let times: f64 = times.to_string().parse().unwrap_or(f64::INFINITY);
        if text.len() as f64 * times > LONGEST_TEXT as f64 {
            stop(Stopped::TooBig);
        }
    }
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
    let steps = STEPS.get().wrapping_add(1);
    STEPS.set(steps);
    // Mỗi bước chỉ làm giá trị sâu thêm một cấp, nên không cần đo mọi lần.
    if steps.is_multiple_of(256) && is_too_deep(value) {
        stop(Stopped::TooDeep);
    }
}

thread_local! {
    static STEPS: Cell<u32> = const { Cell::new(0) };
}

/// Đi xuống từng cấp và chỉ nhìn một phần của mỗi cấp, đủ để thấy một giá trị cứ bị bọc thêm mãi.
fn is_too_deep(value: &Val) -> bool {
    const LOOKED: usize = 1000;
    const WIDTH: usize = 4;
    let is_nested = |value: &&Val| matches!(value, Val::Arr(_) | Val::Obj(_));
    let mut level = vec![value];
    for _ in 0..DEEPEST {
        let mut next = vec![];
        for value in level {
            match value {
                Val::Arr(items) => next.extend(items.iter().take(LOOKED).filter(is_nested)),
                Val::Obj(fields) => next.extend(fields.values().take(LOOKED).filter(is_nested)),
                _ => {}
            }
        }
        if next.is_empty() {
            return false;
        }
        next.truncate(WIDTH);
        level = next;
    }
    true
}

/// Vòng lặp trong jq chỉ có hai đường: hàm gọi lại chính nó, và `range` không có điểm cuối. Chèn một
/// bước kiểm tra vào cả hai thì chương trình nào cũng dừng được.
pub(super) fn watched(def: Def<&str>) -> Def<&str> {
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
        Term::Call("range", args) => then(Term::Call("range", all(args)), COUNTED),
        Term::Call(name, args) => Term::Call(name, all(args)),
        Term::BinOp(left, BinaryOp::Math(Math::Mul), right) => {
            then(Term::Call(TIMES, vec![watch(*left), watch(*right)]), FITS)
        }
        Term::BinOp(left, op @ BinaryOp::Math(Math::Add), right) => {
            then(Term::BinOp(boxed(left), op, boxed(right)), FITS)
        }
        Term::BinOp(left, BinaryOp::UpdateMath(op @ (Math::Add | Math::Mul)), right) => {
            // `a += b` chính là `b as $x | a |= . + $x`, và viết vậy thì phép cộng được kiểm tra ở trên.
            let sum = Term::BinOp(
                Box::new(Term::Id),
                BinaryOp::Math(op),
                Box::new(Term::Var(RIGHT)),
            );
            let update = Term::BinOp(boxed(left), BinaryOp::Update, Box::new(watch(sum)));
            let bind = BinaryOp::Pipe(Some(Pattern::Var(RIGHT)));
            Term::BinOp(boxed(right), bind, Box::new(then(update, FITS)))
        }
        Term::BinOp(
            left,
            op @ (BinaryOp::Assign
            | BinaryOp::Update
            | BinaryOp::UpdateMath(_)
            | BinaryOp::UpdateAlt),
            right,
        ) => then(Term::BinOp(boxed(left), op, boxed(right)), FITS),
        Term::BinOp(left, op, right) => Term::BinOp(boxed(left), op, boxed(right)),
        Term::Arr(Some(inner)) => then(Term::Arr(Some(boxed(inner))), FITS),
        Term::Obj(pairs) => {
            // `{"a"}` lấy luôn chữ làm tên của trường, nên chữ đó phải còn nguyên dạng.
            let pair = |(key, value): (_, Option<_>)| match (key, value) {
                (Term::Str(format, parts), None) => (inside(format, parts), None),
                (key, value) => (watch(key), value.map(watch)),
            };
            then(Term::Obj(pairs.into_iter().map(pair).collect()), FITS)
        }
        Term::Str(format, parts) => {
            let is_made = parts
                .iter()
                .any(|part| matches!(part, lex::StrPart::Term(_)));
            let text = inside(format, parts);
            if is_made { then(text, FITS) } else { text }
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
        Term::Id
        | Term::Recurse
        | Term::Num(_)
        | Term::Arr(None)
        | Term::Break(_)
        | Term::Var(_) => term,
    }
}

fn inside<'s>(
    format: Option<&'s str>,
    parts: Vec<lex::StrPart<&'s str, Program<'s>>>,
) -> Program<'s> {
    let part = |part| match part {
        lex::StrPart::Term(term) => lex::StrPart::Term(watch(term)),
        other => other,
    };
    Term::Str(format, parts.into_iter().map(part).collect())
}
