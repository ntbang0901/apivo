//! Answers prompts such as `{{?OTP code}}` before anything is sent.

use std::collections::HashMap;

use anyhow::{Result, bail};
use s1post_dynamic::expression::Question;
use s1post_runner::{Listener, Reveal};

use crate::{
    ask::{self, Answer},
    masks::Masks,
    text::clean,
};

/// Answers for `questions`, taken from `--answer` and then from the person at the terminal. A prompt that
/// already has a value is not asked. `preview` only builds the request, so missing answers are fine.
pub async fn collect(
    questions: &[Question],
    given: &[(String, String)],
    preview: bool,
    masks: &Masks,
) -> Result<HashMap<String, String>> {
    let mut answers: HashMap<String, String> = given.iter().cloned().collect();
    let mut missing = vec![];
    for question in questions {
        match answers.get(&question.name) {
            Some(value) => check(question, value)?,
            None if preview || question.default.is_some() => {}
            None => match prompt(question).await? {
                Some(value) => _ = answers.insert(question.name.clone(), value),
                None => missing.push(question.name.as_str()),
            },
        }
    }
    if !missing.is_empty() {
        // The name is not copied into the example, because errors mask whatever follows names like "PIN=".
        bail!(
            "unanswered: {}. Answer each with --answer 'NAME=ANSWER'",
            missing.join(", ")
        );
    }
    let secrets = questions.iter().filter(|one| one.masked);
    for value in secrets.filter_map(|one| answers.get(&one.name)) {
        masks.reveal(Reveal::Secret(value));
    }
    Ok(answers)
}

/// Names given with `--answer` that nothing asks for, usually typos.
pub fn unused<'a>(questions: &[Question], given: &'a [(String, String)]) -> Vec<&'a str> {
    let asked = |name: &str| questions.iter().any(|one| one.name == name);
    let names = given.iter().map(|(name, _)| name.as_str());
    names.filter(|name| !asked(name)).collect()
}

/// The answer is not repeated, because it may be a password.
fn check(question: &Question, value: &str) -> Result<()> {
    if !question.options.is_empty() && !question.options.iter().any(|one| one == value) {
        bail!(
            "\"{}\" only accepts {}",
            question.name,
            question.options.join(", ")
        );
    }
    Ok(())
}

/// `None` when there is nobody to ask.
async fn prompt(question: &Question) -> Result<Option<String>> {
    let choices = match question.options.is_empty() {
        true => String::new(),
        false => format!(" ({})", question.options.join(", ")),
    };
    let text = format!("{}{choices}: ", question.name).replace('\n', " ");
    let text = clean(&text);
    loop {
        let typed = match question.masked {
            true => ask::hidden(&text).await,
            false => ask::line(&text).await,
        };
        match typed {
            Answer::Typed(value) => match check(question, &value) {
                Ok(()) => return Ok(Some(value)),
                Err(error) => ask::show(&clean(&format!("{error}\n"))),
            },
            Answer::Cancelled => bail!("cancelled, nothing was sent"),
            Answer::Nobody => return Ok(None),
        }
    }
}
