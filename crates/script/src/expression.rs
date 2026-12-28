//! `{{name | function}}` for `replaceIn`. Expressions that need to ask the user, read a file or read another response
//! cannot be computed by scripts, and are left as they are.

use s1post_dynamic::expression::{Context, Expression, Outcome, Question, ResponseRef, Source};

/// The names of the variables the expression needs, in the order [`value`] takes their values. `None` when it is not an expression.
pub(crate) fn names(text: &str) -> Option<Vec<String>> {
    let expression = parse(text)?;
    Some(expression.variables().map(str::to_owned).collect())
}

pub(crate) fn value(text: &str, values: Vec<Option<String>>) -> Option<String> {
    let expression = parse(text)?;
    let known = Known(expression.variables().zip(values).collect());
    match expression.evaluate(&known) {
        Outcome::Value(value) => Some(value),
        Outcome::Missing | Outcome::Failed(_) => None,
    }
}

fn parse(text: &str) -> Option<Expression> {
    let expression = Expression::parse(text)?.ok()?;
    matches!(expression.source, Source::Variable(_)).then_some(expression)
}

struct Known<'a>(Vec<(&'a str, Option<String>)>);

impl Context for Known<'_> {
    fn variable(&self, name: &str) -> Option<String> {
        let (_, value) = self.0.iter().find(|(known, _)| *known == name)?;
        value.clone()
    }

    fn answer(&self, _: &Question) -> Option<String> {
        None
    }

    fn file(&self, _: &str) -> Result<Vec<u8>, String> {
        Err(String::new())
    }

    fn response(&self, _: &ResponseRef) -> Result<Option<String>, String> {
        Ok(None)
    }
}
