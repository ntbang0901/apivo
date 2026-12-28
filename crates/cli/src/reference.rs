//! Describes the commands from their argument declarations, so it matches the real commands: for `describe`,
//! shell completion, the man page and Markdown documentation.

use clap::{Arg, ArgAction, Command, CommandFactory};
use serde::Serialize;

use crate::args::Cli;

#[derive(Serialize)]
pub struct CommandInfo {
    /// The words after `s1post`, for example `request update`.
    pub name: String,
    pub about: String,
    pub usage: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
    pub args: Vec<ArgInfo>,
    /// Examples, exit codes and notes, as in `--help`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub notes: String,
    /// Has subcommands, so it cannot run on its own.
    #[serde(skip)]
    pub group: bool,
}

#[derive(Serialize)]
pub struct ArgInfo {
    /// The flag as typed, for example `--header`, or an argument name such as `<REQUEST>`.
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub short: Option<String>,
    /// Name of the value the flag takes. Empty for on/off flags.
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

/// Every command, parents before children.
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

/// Documentation of every command, printed by `s1post describe --markdown`.
pub fn markdown() -> String {
    let mut out = String::from(
        "# s1post command line\n\n\
         This file is generated from the argument declarations by `s1post describe --markdown`, do not edit it by hand.\n\n\
         Conventions shared by the commands that work on a workspace:\n\n\
         - The workspace holding the current folder is the one meant. `--workspace <FOLDER|NAME>` picks another.\n\
         - Items are given as a file path, a name path such as `Shop/Orders/Get`, or an ID. When a name matches several, the command lists them and stops.\n\
         - `--json` prints JSON with stable keys to stdout; all messages go to stderr. Errors look like `{\"error\": {\"code\", \"message\"}}`.\n\
         - Without a terminal nothing is ever asked. Deleting needs `--yes`.\n\
         - Exit codes: 0 success, 1 a failed test, a failed request or lint errors, 2 an invalid command or a read or write failure.\n",
    );
    let all = commands();
    // Shared flags are described above; repeating them in every table only gets in the way.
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
            out += "\n| Option | Meaning |\n|---|---|\n";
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

/// Man page of every command, generated from the same declarations.
pub fn man() -> String {
    // A backslash starts a roff command, as does a line starting with a dot or single quote.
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
        ".TH S1POST 1 \"\" \"s1post {}\"\n.SH NAME\ns1post \\- send requests, run collections and manage API workspaces\n\
         .SH SYNOPSIS\n.B s1post\n.I command\n[options]\n.SH COMMANDS\n",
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

    #[test]
    fn the_markdown_reference_covers_every_command() {
        let text = markdown();
        for command in commands() {
            let title = format!("# s1post {}\n", command.name);
            assert!(text.contains(&title), "{}", command.name);
        }
    }
}
