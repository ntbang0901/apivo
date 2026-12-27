//! Mô tả các lệnh, sinh từ chính khai báo tham số nên không lệch với lệnh thật: cho `describe`, bản
//! tự điền của shell và `docs/dong-lenh.md`.

use clap::{Arg, ArgAction, Command, CommandFactory};
use serde::Serialize;

use crate::args::Cli;

#[derive(Serialize)]
pub struct CommandInfo {
    /// Các chữ sau `s1post`, ví dụ `request update`.
    pub name: String,
    pub about: String,
    pub usage: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
    pub args: Vec<ArgInfo>,
    /// Ví dụ, mã thoát và lưu ý, như trong `--help`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub notes: String,
    /// Có lệnh con thì bản thân nó không chạy được.
    #[serde(skip)]
    pub group: bool,
}

#[derive(Serialize)]
pub struct ArgInfo {
    /// Cờ như gõ, ví dụ `--header`, hoặc tên đối số như `<REQUEST>`.
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub short: Option<String>,
    /// Tên của giá trị cờ nhận. Trống là cờ bật tắt.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    pub help: String,
    pub required: bool,
    pub repeatable: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<String>,
    #[serde(skip)]
    pub positional: bool,
}

/// Mọi lệnh, lệnh cha đứng trước lệnh con.
pub fn commands() -> Vec<CommandInfo> {
    let mut root = Cli::command();
    root.build();
    let mut all = vec![];
    for command in root.get_subcommands() {
        walk(command, "", &mut all);
    }
    all
}

fn walk(command: &Command, above: &str, all: &mut Vec<CommandInfo>) {
    if command.is_hide_set() || command.get_name() == "help" {
        return;
    }
    let name = format!("{above}{}", command.get_name());
    let group = command.has_subcommands();
    let usage = command.clone().render_usage().to_string();
    let usage = usage
        .split_once(": ")
        .map_or(usage.as_str(), |(_, rest)| rest);
    all.push(CommandInfo {
        about: text(command.get_about()),
        usage: usage.trim().to_owned(),
        aliases: command.get_visible_aliases().map(str::to_owned).collect(),
        args: command
            .get_arguments()
            .filter(|arg| !arg.is_hide_set() && !group)
            .filter(|arg| !matches!(arg.get_id().as_str(), "help" | "version"))
            .map(info)
            .collect(),
        notes: text(command.get_after_help()),
        group,
        name: name.clone(),
    });
    for one in command.get_subcommands() {
        walk(one, &format!("{name} "), all);
    }
}

fn info(arg: &Arg) -> ArgInfo {
    let takes = arg.get_action().takes_values();
    let value = arg
        .get_value_names()
        .map(|names| names.join(" "))
        .filter(|_| takes);
    let positional = arg.is_positional();
    let name = match arg.get_long() {
        Some(long) => format!("--{long}"),
        None => format!("<{}>", value.as_deref().unwrap_or(arg.get_id().as_str())),
    };
    let values = match takes {
        true => arg
            .get_possible_values()
            .iter()
            .filter(|value| !value.is_hide_set())
            .map(|value| value.get_name().to_owned())
            .collect(),
        false => vec![],
    };
    ArgInfo {
        name,
        short: arg.get_short().map(|short| format!("-{short}")),
        value: value.filter(|_| !positional),
        help: text(arg.get_help()),
        required: arg.is_required_set(),
        repeatable: matches!(arg.get_action(), ArgAction::Append),
        values,
        positional,
    }
}

fn text(text: Option<&clap::builder::StyledStr>) -> String {
    text.map(ToString::to_string).unwrap_or_default()
}

/// Nội dung của `docs/dong-lenh.md`.
pub fn markdown() -> String {
    let mut out = String::from(
        "# Dòng lệnh s1post\n\n\
         File này sinh từ chính khai báo tham số bằng `s1post describe --markdown`, đừng sửa tay.\n\n\
         Quy ước chung của các lệnh làm việc với workspace:\n\n\
         - Đứng trong thư mục nào thì hiểu là workspace chứa thư mục đó. `--workspace <THƯ MỤC|TÊN>` chỉ nơi khác.\n\
         - Phần tử được chỉ bằng đường dẫn file, đường dẫn tên như `Cửa hàng/Đơn/Xem`, hoặc ID. Tên trúng nhiều chỗ thì lệnh liệt kê các chỗ đó rồi dừng.\n\
         - `--json` in JSON có khóa cố định ra stdout, mọi lời báo ra stderr. Lỗi có dạng `{\"error\": {\"code\", \"message\"}}`.\n\
         - Không có terminal thì không bao giờ hỏi. Việc xóa cần `--yes`.\n\
         - Mã thoát: 0 đạt, 1 có test hỏng, request lỗi hoặc lint có lỗi, 2 lệnh sai hoặc không đọc ghi được.\n",
    );
    let all = commands();
    // Cờ chung đã nói ở trên, nhắc lại ở từng bảng chỉ làm khó đọc.
    let common: Vec<(String, String)> = all
        .iter()
        .find(|command| command.name == "env list")
        .map(|command| {
            let pairs = command.args.iter();
            pairs
                .map(|arg| (arg.name.clone(), arg.help.clone()))
                .collect()
        })
        .unwrap_or_default();
    for mut command in all {
        command
            .args
            .retain(|arg| !common.contains(&(arg.name.clone(), arg.help.clone())));
        let level = if command.name.contains(' ') {
            "###"
        } else {
            "##"
        };
        out += &format!("\n{level} s1post {}\n\n{}\n", command.name, command.about);
        if command.group {
            if !command.notes.is_empty() {
                out += &format!("\n```text\n{}\n```\n", command.notes);
            }
            continue;
        }
        out += &format!("\n```text\n{}\n```\n", command.usage);
        if !command.args.is_empty() {
            out += "\n| Tham số | Ý nghĩa |\n|---|---|\n";
            for arg in &command.args {
                let mut name = arg.name.clone();
                if let Some(value) = &arg.value {
                    name += &format!(" <{value}>");
                }
                if let Some(short) = &arg.short {
                    name = format!("{short}, {name}");
                }
                let mut help = arg.help.replace('\n', " ");
                if !arg.values.is_empty() && !help.contains(&arg.values[0]) {
                    help += &format!(" ({})", arg.values.join(", "));
                }
                let cell = |text: &str| text.replace('|', "\\|");
                out += &format!("| `{}` | {} |\n", cell(&name), cell(&help));
            }
        }
        if !command.notes.is_empty() {
            out += &format!("\n```text\n{}\n```\n", command.notes);
        }
    }
    out
}

/// Trang man của mọi lệnh, sinh từ cùng khai báo.
pub fn man() -> String {
    // Dấu gạch chéo ngược là lệnh của roff; dòng mở đầu bằng dấu chấm hay nháy đơn cũng vậy.
    let line = |text: &str| {
        let text = text.replace('\\', "\\e").replace('-', "\\-");
        match text.starts_with(['.', '\'']) {
            true => format!("\\&{text}\n"),
            false => format!("{text}\n"),
        }
    };
    let block = |text: &str| {
        let lines: String = text.lines().map(line).collect();
        format!(".nf\n{lines}.fi\n")
    };
    let mut page = format!(
        ".TH S1POST 1 \"\" \"s1post {}\"\n.SH NAME\ns1post \\- gửi request, chạy collection và quản lý workspace API\n\
         .SH SYNOPSIS\n.B s1post\n.I lệnh\n[tùy chọn]\n.SH COMMANDS\n",
        env!("CARGO_PKG_VERSION")
    );
    for command in commands() {
        page += &format!(".SS s1post {}\n{}", command.name, line(&command.about));
        if !command.group {
            page += &block(&command.usage);
        }
        for arg in &command.args {
            let mut name = arg.name.clone();
            if let Some(short) = &arg.short {
                name = format!("{short}, {name}");
            }
            if let Some(value) = &arg.value {
                name += &format!(" <{value}>");
            }
            page += &format!(".TP\n{}{}", line(&name), line(&arg.help.replace('\n', " ")));
        }
        if !command.notes.is_empty() {
            page += &format!(".PP\n{}", block(&command.notes));
        }
    }
    page
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_and_argument_says_what_it_does() {
        for command in commands() {
            assert!(!command.about.is_empty(), "{}", command.name);
            for arg in &command.args {
                assert!(!arg.help.is_empty(), "{} {}", command.name, arg.name);
            }
        }
    }

    /// Sửa lệnh rồi thì sinh lại bằng `S1POST_WRITE_DOCS=1 cargo test -p s1post-cli`.
    #[test]
    fn the_command_reference_is_up_to_date() {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/dong-lenh.md");
        let now = markdown();
        if std::env::var_os("S1POST_WRITE_DOCS").is_some() {
            std::fs::write(file, &now).unwrap();
        }
        let written = std::fs::read_to_string(file).unwrap_or_default();
        assert!(written == now, "docs/dong-lenh.md đã cũ");
    }
}
