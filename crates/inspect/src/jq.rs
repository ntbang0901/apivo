//! Filters JSON with jq.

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

/// Each result is on its own line, as with `jq -c`. Several concatenated values are filtered one by
/// one.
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
            BadExpression::new("this content is not JSON, so it cannot be filtered")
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

/// A small value in memory may be referenced a great many times, so watch it while writing.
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
    // The library's own function for converting this error exits the whole app when a program calls `halt`.
    let Ok(error) = error.get_err() else {
        return BadExpression::new("halt cannot be used here; use empty to drop a result");
    };
    let mut message = Excerpt::default();
    let _ = write!(message, "{error}");
    BadExpression::new(format!("jq says: {}", message.finish()))
}

/// jq's message copies the whole offending value, sometimes the whole response. Keep only the start and end.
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

/// To compose with the user's program, which does not live forever as built-ins do.
fn shorter<'s>(def: Def<&'static str>) -> Def<&'s str> {
    def
}

fn parse(program: &str) -> Result<Term<&str>, BadExpression> {
    let tokens = Lexer::new(program).lex().map_err(|errors| {
        let Some((expected, rest)) = errors.into_iter().next() else {
            return BadExpression::new("could not read this expression");
        };
        let message = match expected {
            lex::Expect::Delim("(") => "a ) is missing here",
            lex::Expect::Delim("[") => "a ] is missing here",
            lex::Expect::Delim("{") => "a } is missing here",
            lex::Expect::Delim(_) => "a closing quote is missing here",
            lex::Expect::Digit => "a digit is missing",
            lex::Expect::Ident => "a name is missing",
            lex::Expect::Escape | lex::Expect::Unicode => "invalid escape in the string",
            _ => "unexpected character",
        };
        BadExpression::at(program, offset(program, rest), message)
    })?;
    Parser::new(&tokens)
        .parse(|parser| parser.term())
        .map_err(|errors| {
            let Some((expected, found)) = errors.into_iter().next() else {
                return BadExpression::new("could not read this expression");
            };
            let at = offset(program, lex::Token::opt_as_str(found, program));
            let message = match expected {
                parse::Expect::Just(word) => format!("{word} is expected here"),
                parse::Expect::ElseOrEnd => "else or end is expected here".into(),
                parse::Expect::Key | parse::Expect::Ident | parse::Expect::Var => {
                    "a name is missing here".into()
                }
                parse::Expect::Nothing => "unexpected input from here on".into(),
                _ if at == program.len() => "this expression is incomplete".into(),
                _ => "unexpected input here".into(),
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
        compile::Undefined::Var => "variable",
        compile::Undefined::Label => "label",
        _ => "function",
    };
    let message = format!("jq has no {what} {name} with this number of arguments");
    BadExpression::at(program, offset(program, name), message)
}

/// `part` is a slice of `whole`. A slice taken from elsewhere counts as being at the end.
fn offset(whole: &str, part: &str) -> usize {
    let start = (part.as_ptr() as usize).wrapping_sub(whole.as_ptr() as usize);
    if whole.is_char_boundary(start) {
        start
    } else {
        whole.len()
    }
}
