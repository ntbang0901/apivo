//! Trả lời các câu dạng `{{?Mã OTP}}` trước khi gửi bất cứ gì.

use std::collections::HashMap;

use anyhow::{Result, bail};
use s1post_dynamic::expression::Question;
use s1post_runner::{Listener, Reveal};

use crate::{
    ask::{self, Answer},
    masks::Masks,
    text::clean,
};

/// Câu trả lời cho `questions`, lấy từ `--answer` rồi tới người đang ngồi trước terminal. Câu có sẵn
/// giá trị thì không hỏi. `preview` là chỉ dựng request ra xem, nên thiếu cũng được.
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
        // Không chép tên vào ví dụ, vì câu lỗi che mọi thứ đứng sau những tên như "PIN=".
        bail!(
            "chưa trả lời: {}. Trả lời từng câu bằng --answer 'TÊN=CÂU TRẢ LỜI'",
            missing.join(", ")
        );
    }
    let secrets = questions.iter().filter(|one| one.masked);
    for value in secrets.filter_map(|one| answers.get(&one.name)) {
        masks.reveal(Reveal::Secret(value));
    }
    Ok(answers)
}

/// Những tên trong `--answer` mà không câu nào hỏi, thường là gõ nhầm.
pub fn unused<'a>(questions: &[Question], given: &'a [(String, String)]) -> Vec<&'a str> {
    let asked = |name: &str| questions.iter().any(|one| one.name == name);
    let names = given.iter().map(|(name, _)| name.as_str());
    names.filter(|name| !asked(name)).collect()
}

/// Câu trả lời không được in lại, vì nó có thể là mật khẩu.
fn check(question: &Question, value: &str) -> Result<()> {
    if !question.options.is_empty() && !question.options.iter().any(|one| one == value) {
        bail!(
            "\"{}\" chỉ nhận {}",
            question.name,
            question.options.join(", ")
        );
    }
    Ok(())
}

/// `None` khi không có ai để hỏi.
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
            Answer::Cancelled => bail!("đã thôi, chưa gửi gì"),
            Answer::Nobody => return Ok(None),
        }
    }
}
