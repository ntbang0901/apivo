use std::error::Error as _;

use clap::error::{ContextKind, ContextValue, Error, ErrorKind};

use crate::problem;

/// Lời báo lỗi khi gõ sai lệnh. clap chỉ có lời báo tiếng Anh.
pub fn explain(error: &Error) -> String {
    problem::hide(&describe(error))
}

fn describe(error: &Error) -> String {
    let arg = text(error, ContextKind::InvalidArg);
    let value = text(error, ContextKind::InvalidValue);
    let value = problem::typed(&value);
    match error.kind() {
        ErrorKind::InvalidValue if value.is_empty() => format!("thiếu giá trị cho {arg}"),
        ErrorKind::InvalidValue => format!(
            "\"{value}\" không dùng được cho {arg}, chọn một trong: {}",
            text(error, ContextKind::ValidValue)
        ),
        ErrorKind::ValueValidation => {
            let reason = error.source().map(ToString::to_string).unwrap_or_default();
            if arg.ends_with("GIÁ TRỊ>") {
                // Người dùng quên dấu "=" thì phần gõ sai có thể chính là mật khẩu.
                return format!("{arg} {reason}");
            }
            format!("\"{value}\" không dùng được cho {arg}: {reason}")
        }
        ErrorKind::UnknownArgument => {
            let what = format!("không có tùy chọn {arg}");
            with_suggestion(what, text(error, ContextKind::SuggestedArg))
        }
        ErrorKind::InvalidSubcommand => {
            let name = text(error, ContextKind::InvalidSubcommand);
            let suggestion = text(error, ContextKind::SuggestedSubcommand);
            let name = problem::typed(&name);
            with_suggestion(format!("không có lệnh \"{name}\""), suggestion)
        }
        ErrorKind::ArgumentConflict => {
            let other = text(error, ContextKind::PriorArg);
            if arg == other {
                return format!("{arg} được ghi hai lần");
            }
            format!("không dùng {arg} cùng với {other}")
        }
        ErrorKind::MissingRequiredArgument => format!("thiếu {arg}"),
        ErrorKind::TooManyValues => format!("thừa giá trị \"{value}\""),
        ErrorKind::TooFewValues | ErrorKind::WrongNumberOfValues => {
            format!("sai số lượng giá trị cho {arg}")
        }
        ErrorKind::InvalidUtf8 => "có tham số không phải UTF-8".to_owned(),
        _ => error.to_string(),
    }
}

fn with_suggestion(what: String, suggestion: String) -> String {
    if suggestion.is_empty() {
        what
    } else {
        format!("{what}, có phải bạn muốn gõ {suggestion}?")
    }
}

fn text(error: &Error, kind: ContextKind) -> String {
    match error.get(kind) {
        Some(ContextValue::String(text)) => text.clone(),
        Some(ContextValue::Strings(all)) => all.join(", "),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;
    use crate::args::Cli;

    fn said(args: &[&str]) -> String {
        let all = ["s1post"].iter().chain(args);
        explain(&Cli::try_parse_from(all).unwrap_err())
    }

    #[test]
    fn every_mistake_is_explained_in_vietnamese() {
        for (args, expected) in [
            (&["run"][..], "thiếu <COLLECTION>..."),
            (
                &["run", "c", "--folder"],
                "thiếu giá trị cho --folder <TÊN>",
            ),
            (&["run", "c", "--lạ"], "không có tùy chọn --lạ"),
            (
                &["run", "c", "--fodler", "x"],
                "không có tùy chọn --fodler, có phải bạn muốn gõ --folder?",
            ),
            (
                &["runn", "c"],
                "không có lệnh \"runn\", có phải bạn muốn gõ run?",
            ),
            (
                &["run", "c", "-n", "abc"],
                "\"abc\" không dùng được cho --iteration-count <SỐ>: cần một số nguyên từ 1 trở lên",
            ),
            (
                &["run", "c", "--retry", "x"],
                "\"x\" không dùng được cho --retry <SỐ>: cần một số nguyên từ 0 trở lên",
            ),
            (
                &["run", "c", "--http", "3"],
                "\"3\" không dùng được cho --http <BẢN>, chọn một trong: 1, 2, auto",
            ),
            (
                &["run", "c", "--folder", "a", "--item", "b"],
                "không dùng --folder <TÊN> cùng với --item <TÊN>",
            ),
            (&["send", "a", "b", "c"], "thừa giá trị \"c\""),
            (
                &["send", "a", "-d", "x", "-d", "y"],
                "--body <BODY> được ghi hai lần",
            ),
            (
                &["run", "c", "--env-var", "password:mật-1"],
                "--env-var <TÊN=GIÁ TRỊ> cần dạng TÊN=GIÁ TRỊ",
            ),
            (&["send", "a", "--token=mật-1"], "không có tùy chọn --token"),
            (
                &["send", "a", "--retry", "Zx1Cv2Bn3Mq4"],
                "\"****\" không dùng được cho --retry <SỐ>: cần một số nguyên từ 0 trở lên",
            ),
            (
                &["send", "a", "--timeout-request", "10seconds"],
                "\"10seconds\" không dùng được cho --timeout-request <THỜI GIAN>: không hiểu đơn vị \"seconds\", dùng ms, s, m hoặc h",
            ),
            (&["send", "a", "b", "Zx1Cv2Bn3Mq4"], "thừa giá trị \"****\""),
        ] {
            assert_eq!(said(args), expected, "{args:?}");
        }
    }
}
