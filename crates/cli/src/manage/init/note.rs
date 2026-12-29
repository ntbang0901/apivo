//! The instructions for coding agents in `AGENTS.md` or `CLAUDE.md`, between two marker lines so that
//! running again does not add them twice.

use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use apivo_shared::workspace::real;

use crate::output::{self, Access};

const BEGIN: &str = "<!-- apivo:begin -->";
const END: &str = "<!-- apivo:end -->";
/// A section between the markers of earlier versions, written under the earlier name of the app, is
/// still found and replaced.
const MARKERS: [(&str, &str); 3] = [
    (BEGIN, END),
    ("<!-- s1post:begin -->", "<!-- s1post:end -->"),
    ("<!-- s1post:bắt đầu -->", "<!-- s1post:kết thúc -->"),
];

pub fn candidates(root: &Path) -> [PathBuf; 2] {
    [root.join("AGENTS.md"), root.join("CLAUDE.md")]
}

/// The file that already has the section; otherwise `CLAUDE.md` when the project only has that, else `AGENTS.md`.
pub fn file(root: &Path) -> PathBuf {
    let [agents, claude] = candidates(root);
    if has(&claude) || (!agents.exists() && claude.exists()) {
        claude
    } else {
        agents
    }
}

pub fn has(file: &Path) -> bool {
    fs::read_to_string(file).is_ok_and(|text| MARKERS.iter().any(|(begin, _)| text.contains(begin)))
}

pub fn write(file: &Path, project: &Path, workspace: &Path) -> Result<()> {
    let old = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        // Overwriting a file that cannot be read would lose the user's content.
        Err(error) => return Err(error).with_context(|| file.display().to_string()),
    };
    let new = merged(&old, &section(&real(project), &real(workspace)));
    if new != old {
        output::save(file, Access::Shared, new.as_bytes())?;
    }
    Ok(())
}

fn merged(old: &str, section: &str) -> String {
    let span = MARKERS.iter().find_map(|(begin, end)| {
        let start = old.find(begin)?;
        Some((start, start + old[start..].find(end)? + end.len()))
    });
    match span {
        Some((start, end)) => {
            let rest = old[end..].strip_prefix('\n').unwrap_or(&old[end..]);
            format!("{}{section}{rest}", &old[..start])
        }
        None if old.is_empty() => section.to_owned(),
        None => format!("{}\n\n{section}", old.trim_end_matches('\n')),
    }
}

fn section(project: &Path, workspace: &Path) -> String {
    let place = workspace.strip_prefix(project).unwrap_or(workspace);
    let place = match place.as_os_str().is_empty() {
        true => "the project root".to_owned(),
        false => format!("`{}/`", place.display()),
    };
    format!(
        "{BEGIN}
## Project API

Requests, environments and API tests are in {place} (an apivo workspace, YAML files). Use the
`apivo` command instead of editing the files by hand.

- `apivo describe --json` lists every command. `apivo describe <item>` describes a collection or request.
- `apivo search <text> --json` finds, `apivo request update <item> …` edits.
- `apivo send <item> -e <environment>` sends a saved request, `apivo run <collection>` runs tests.
- After editing run `apivo lint`; before committing run `apivo scan`.
- Never write passwords or tokens into files. Use `apivo env set <environment> <variable> --secret`.
{END}
"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_section_is_added_once_and_leaves_the_rest_alone() {
        let section = format!("{BEGIN}\nnew\n{END}\n");
        let added = merged("# Project\n", &section);
        assert_eq!(added, format!("# Project\n\n{section}"));
        assert_eq!(merged(&added, &section), added);
        let old = format!("a\n{BEGIN}\nold\n{END}\nb\n");
        assert_eq!(merged(&old, &section), format!("a\n{section}b\n"));
        assert_eq!(merged("", &section), section);
    }

    #[test]
    fn a_section_written_by_an_earlier_version_is_replaced_not_repeated() {
        let section = format!("{BEGIN}\nnew\n{END}\n");
        let old = "a\n<!-- s1post:bắt đầu -->\ncũ\n<!-- s1post:kết thúc -->\nb\n";
        assert_eq!(merged(old, &section), format!("a\n{section}b\n"));
    }
}
