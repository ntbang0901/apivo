//! What is actually sent to the agent, and which secrets are about to go along.

use crate::{ApiError, ctx::Ctx, domain::agent::covering, values::Layer};

use super::entries::{ChatItem, ChatItemKind};

/// Shorter values are ordinary words as often as not.
const SHORTEST: usize = 4;
const TITLE: usize = 60;

/// Every secret value of the workspace, under the name a user writes it by.
pub(super) async fn secrets(ctx: &Ctx) -> Result<Vec<(String, String)>, ApiError> {
    let layers = ctx
        .files(|files| {
            let mut layers = vec![vec![Layer::globals(files)]];
            for id in files.environments().to_vec() {
                layers.push(Layer::environments(files, &id));
            }
            for id in files.collections().to_vec() {
                layers.extend(Layer::read(files, &id).map(|layer| vec![layer]));
            }
            Ok(layers)
        })
        .await?;
    let key = ctx.app.vault_key_unused().await.ok().flatten();
    ctx.blocking(move |ctx| {
        let mut found = vec![];
        for layers in &layers {
            for variable in ctx.stack(layers)?.values {
                if variable.kind.as_deref() == Some("secret")
                    && let Some(value) = variable.value.as_str()
                {
                    found.push((format!("{{{{{}}}}}", variable.key), value.to_owned()));
                }
            }
        }
        if let Some(key) = &key {
            for item in ctx.db().vault_items()? {
                if let Ok(Some(value)) = ctx.db().vault_value(key, &item.id) {
                    found.push((format!("{{{{vault:{}}}}}", item.name), value));
                }
            }
        }
        found.retain(|(_, value)| value.len() >= SHORTEST);
        // The longest first, so a secret holding another one is not left half replaced.
        found.sort_by_key(|(_, value)| std::cmp::Reverse(value.len()));
        Ok(found)
    })
    .await
}

/// The names of the secrets whose value is written in `text`.
pub(super) fn named_in(text: &str, secrets: &[(String, String)]) -> Vec<String> {
    let mut left = text.to_owned();
    let mut names = vec![];
    for (name, value) in secrets {
        if left.contains(value) {
            left = left.replace(value, "");
            if !names.contains(name) {
                names.push(name.clone());
            }
        }
    }
    names
}

pub(super) fn with_names(text: &str, secrets: &[(String, String)]) -> String {
    secrets.iter().fold(text.to_owned(), |text, (name, value)| {
        text.replace(value, name)
    })
}

/// The message with what is attached to it. A slash command stays first, so the agent sees it.
pub(super) async fn written(ctx: &Ctx, text: &str, items: &[ChatItem]) -> Result<String, ApiError> {
    if items.is_empty() {
        return Ok(text.to_owned());
    }
    let door = covering(ctx).await?;
    let lines: Vec<String> = items
        .iter()
        .map(|item| {
            let what = match item.kind {
                ChatItemKind::Request => "request",
                ChatItemKind::Folder => "folder",
                ChatItemKind::Collection => "collection",
                ChatItemKind::Environment => "environment",
                ChatItemKind::Send => "past send (read_result)",
                ChatItemKind::Run => "test run (read_result)",
                ChatItemKind::Conflict => "sync conflict (read_result)",
            };
            // Quoted so a name cannot pose as a line of its own.
            let name = serde_json::Value::String(door.text(&item.name));
            format!("- {what} {name}, id {}", item.id)
        })
        .collect();
    Ok(format!(
        "{text}\n\nAttached in apivo, to read with the apivo tools:\n{}",
        lines.join("\n")
    ))
}

/// A conversation is named after its first sentence.
pub(super) fn title(text: &str) -> String {
    let line = text.lines().find(|line| !line.trim().is_empty());
    let line = line.unwrap_or_default().trim();
    let mut title: String = line.chars().take(TITLE).collect();
    if title.len() < line.len() {
        title = format!("{}…", title.trim_end());
    }
    title
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known() -> Vec<(String, String)> {
        vec![
            ("{{long}}".into(), "abcd-efgh".into()),
            ("{{short}}".into(), "abcd".into()),
        ]
    }

    #[test]
    fn a_pasted_secret_is_named_and_can_be_replaced_by_its_name() {
        let text = "why does abcd-efgh fail? 🤔";
        assert_eq!(named_in(text, &known()), ["{{long}}"]);
        assert_eq!(with_names(text, &known()), "why does {{long}} fail? 🤔");
        assert_eq!(named_in("nothing here", &known()), Vec::<String>::new());
    }

    #[test]
    fn a_title_is_the_first_line_cut_between_characters() {
        assert_eq!(title("\n  Vì sao 422?  \nthêm"), "Vì sao 422?");
        assert_eq!(title(&"ộ".repeat(80)), format!("{}…", "ộ".repeat(60)));
        assert_eq!(title(""), "");
    }
}
