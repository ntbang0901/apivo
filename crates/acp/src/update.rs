//! What an agent reports, in the app's own shapes. A kind of update this side does not know is an
//! error for that one message only.

use agent_client_protocol_schema::v1 as acp;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

/// A tool call as far as it has been told. Later messages fill in or replace single fields.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
pub struct ToolLine {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The tool's own name, when the agent gives one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// `read`, `edit`, `delete`, `move`, `search`, `execute`, `think`, `fetch` or `other`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// `pending`, `in_progress`, `completed` or `failed`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[ts(optional, type = "unknown")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input: Option<Value>,
    #[ts(optional, type = "unknown")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<Vec<Content>>,
    /// Files it says it touches.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locations: Option<Vec<String>>,
}

impl ToolLine {
    pub fn merge(&mut self, later: ToolLine) {
        fn take<T>(into: &mut Option<T>, from: Option<T>) {
            if from.is_some() {
                *into = from;
            }
        }
        take(&mut self.title, later.title);
        take(&mut self.name, later.name);
        take(&mut self.kind, later.kind);
        take(&mut self.status, later.status);
        take(&mut self.input, later.input);
        take(&mut self.output, later.output);
        take(&mut self.content, later.content);
        take(&mut self.locations, later.locations);
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Content {
    Text {
        text: String,
    },
    Diff {
        path: String,
        /// `None` for a new file.
        before: Option<String>,
        after: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PlanEntry {
    pub content: String,
    /// `pending`, `in_progress` or `completed`.
    pub status: String,
}

/// A slash command of the agent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Command {
    pub name: String,
    pub description: String,
    /// What to type after the name, when it takes something.
    pub hint: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Mode {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Modes {
    pub current: String,
    pub all: Vec<Mode>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SettingChoice {
    pub value: String,
    pub name: String,
}

/// A choice the agent offers, such as the model.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Setting {
    pub id: String,
    pub name: String,
    pub category: Option<String>,
    pub current: String,
    pub choices: Vec<SettingChoice>,
}

/// How full the model's context is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct Usage {
    #[ts(type = "number")]
    pub used: u64,
    #[ts(type = "number")]
    pub size: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Update {
    Text(String),
    Thought(String),
    /// Only while an earlier conversation is replayed.
    UserText(String),
    Tool(Box<ToolLine>),
    Plan(Vec<PlanEntry>),
    Commands(Vec<Command>),
    Mode(String),
    Settings(Vec<Setting>),
    Title(String),
    Usage(Usage),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ChoiceKind {
    AllowOnce,
    AllowAlways,
    RejectOnce,
    RejectAlways,
}

/// One answer an agent offers to its own question.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Choice {
    pub id: String,
    pub name: String,
    pub kind: ChoiceKind,
}

/// An agent asking whether it may do something.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct Permission {
    pub tool: ToolLine,
    pub choices: Vec<Choice>,
}

/// The name an enum is sent under.
fn word(value: &impl Serialize) -> Option<String> {
    serde_json::to_value(value)
        .ok()?
        .as_str()
        .map(str::to_owned)
}

fn text(block: &acp::ContentBlock) -> String {
    match block {
        acp::ContentBlock::Text(text) => text.text.clone(),
        acp::ContentBlock::ResourceLink(link) => link.uri.clone(),
        acp::ContentBlock::Image(_) => "[image]".into(),
        acp::ContentBlock::Audio(_) => "[audio]".into(),
        _ => "[attachment]".into(),
    }
}

fn contents(all: &[acp::ToolCallContent]) -> Vec<Content> {
    all.iter()
        .filter_map(|one| match one {
            acp::ToolCallContent::Content(one) => Some(Content::Text {
                text: text(&one.content),
            }),
            acp::ToolCallContent::Diff(diff) => Some(Content::Diff {
                path: diff.path.display().to_string(),
                before: diff.old_text.clone(),
                after: diff.new_text.clone(),
            }),
            _ => None,
        })
        .collect()
}

fn places(all: &[acp::ToolCallLocation]) -> Vec<String> {
    all.iter()
        .map(|one| one.path.display().to_string())
        .collect()
}

fn line(call: acp::ToolCall) -> ToolLine {
    let mut line = ToolLine {
        id: call.tool_call_id.to_string(),
        title: Some(call.title),
        name: call.name,
        kind: word(&call.kind),
        status: word(&call.status),
        input: call.raw_input,
        output: call.raw_output,
        content: Some(contents(&call.content)),
        locations: Some(places(&call.locations)),
    };
    if call
        .meta
        .is_some_and(|meta| meta.get("is_mcp_tool_call") == Some(&Value::Bool(true)))
    {
        name_server_tool(&mut line);
    }
    line
}

/// Writes the name the way other agents do, from an input of `server`, `tool` and `arguments`.
fn name_server_tool(line: &mut ToolLine) {
    let Some(input) = &line.input else { return };
    let (Some(server), Some(tool)) = (input["server"].as_str(), input["tool"].as_str()) else {
        return;
    };
    line.name = Some(format!("mcp__{server}__{tool}"));
    line.input = input.get("arguments").cloned();
}

fn changed(call: acp::ToolCallUpdate) -> ToolLine {
    let fields = call.fields;
    ToolLine {
        id: call.tool_call_id.to_string(),
        title: fields.title,
        name: fields.name,
        kind: fields.kind.and_then(|kind| word(&kind)),
        status: fields.status.and_then(|status| word(&status)),
        input: fields.raw_input,
        output: fields.raw_output,
        content: fields.content.map(|all| contents(&all)),
        locations: fields.locations.map(|all| places(&all)),
    }
}

fn command(one: acp::AvailableCommand) -> Command {
    Command {
        name: one.name,
        description: one.description,
        hint: match one.input {
            Some(acp::AvailableCommandInput::Unstructured(input)) => Some(input.hint),
            _ => None,
        },
    }
}

pub(crate) fn modes(state: acp::SessionModeState) -> Modes {
    Modes {
        current: state.current_mode_id.to_string(),
        all: state
            .available_modes
            .into_iter()
            .map(|one| Mode {
                id: one.id.to_string(),
                name: one.name,
                description: one.description,
            })
            .collect(),
    }
}

/// Only choices between named values; other kinds have no control to show yet.
pub(crate) fn settings(all: Vec<acp::SessionConfigOption>) -> Vec<Setting> {
    let choice = |one: acp::SessionConfigSelectOption| SettingChoice {
        value: one.value.to_string(),
        name: one.name,
    };
    all.into_iter()
        .filter_map(|one| {
            let acp::SessionConfigKind::Select(select) = one.kind else {
                return None;
            };
            let choices = match select.options {
                acp::SessionConfigSelectOptions::Ungrouped(all) => {
                    all.into_iter().map(choice).collect()
                }
                acp::SessionConfigSelectOptions::Grouped(groups) => groups
                    .into_iter()
                    .flat_map(|group| group.options)
                    .map(choice)
                    .collect(),
                _ => return None,
            };
            Some(Setting {
                id: one.id.to_string(),
                name: one.name,
                category: one.category.and_then(|category| word(&category)),
                current: select.current_value.to_string(),
                choices,
            })
        })
        .collect()
}

/// The session a `session/update` is about and what it says. `Ok(None)` for kinds that carry nothing
/// to show.
pub(crate) fn update(params: Value) -> Result<(String, Option<Update>), String> {
    let kind = params["update"]["sessionUpdate"]
        .as_str()
        .unwrap_or("?")
        .to_owned();
    let told: acp::SessionNotification = serde_json::from_value(params)
        .map_err(|error| format!("session update `{kind}` was not understood: {error}"))?;
    let update = match told.update {
        acp::SessionUpdate::AgentMessageChunk(chunk) => Some(Update::Text(text(&chunk.content))),
        acp::SessionUpdate::AgentThoughtChunk(chunk) => Some(Update::Thought(text(&chunk.content))),
        acp::SessionUpdate::UserMessageChunk(chunk) => Some(Update::UserText(text(&chunk.content))),
        acp::SessionUpdate::ToolCall(call) => Some(Update::Tool(Box::new(line(call)))),
        acp::SessionUpdate::ToolCallUpdate(call) => Some(Update::Tool(Box::new(changed(call)))),
        acp::SessionUpdate::Plan(plan) => Some(Update::Plan(
            plan.entries
                .into_iter()
                .map(|one| PlanEntry {
                    status: word(&one.status).unwrap_or_default(),
                    content: one.content,
                })
                .collect(),
        )),
        acp::SessionUpdate::AvailableCommandsUpdate(all) => Some(Update::Commands(
            all.available_commands.into_iter().map(command).collect(),
        )),
        acp::SessionUpdate::CurrentModeUpdate(mode) => {
            Some(Update::Mode(mode.current_mode_id.to_string()))
        }
        acp::SessionUpdate::ConfigOptionUpdate(all) => {
            Some(Update::Settings(settings(all.config_options)))
        }
        acp::SessionUpdate::SessionInfoUpdate(info) => {
            info.title.value().map(|title| Update::Title(title.clone()))
        }
        acp::SessionUpdate::UsageUpdate(usage) => Some(Update::Usage(Usage {
            used: usage.used,
            size: usage.size,
        })),
        _ => None,
    };
    Ok((told.session_id.to_string(), update))
}

/// The session and the question of a `session/request_permission`.
pub(crate) fn permission(params: Value) -> Result<(String, Permission), String> {
    let asked: acp::RequestPermissionRequest = serde_json::from_value(params)
        .map_err(|error| format!("a permission question was not understood: {error}"))?;
    let choices = asked
        .options
        .into_iter()
        .filter_map(|one| {
            let kind = match one.kind {
                acp::PermissionOptionKind::AllowOnce => ChoiceKind::AllowOnce,
                acp::PermissionOptionKind::AllowAlways => ChoiceKind::AllowAlways,
                acp::PermissionOptionKind::RejectOnce => ChoiceKind::RejectOnce,
                acp::PermissionOptionKind::RejectAlways => ChoiceKind::RejectAlways,
                // What it would grant is unknown, so it is not offered.
                _ => return None,
            };
            Some(Choice {
                id: one.option_id.to_string(),
                name: one.name,
                kind,
            })
        })
        .collect();
    let permission = Permission {
        tool: changed(asked.tool_call),
        choices,
    };
    Ok((asked.session_id.to_string(), permission))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn told(update_: Value) -> Result<Option<Update>, String> {
        update(json!({ "sessionId": "s", "update": update_ })).map(|(_, update)| update)
    }

    /// Codex reports a tool of an MCP server as something it runs, naming it only in the input.
    #[test]
    fn a_tool_of_an_mcp_server_is_known_by_its_name() {
        let input = json!({ "server": "apivo", "tool": "edit", "arguments": { "changes": [] } });
        let call = |marked: bool| {
            let mut call = json!({ "sessionUpdate": "tool_call", "toolCallId": "t1",
                "title": "apivo: edit", "kind": "execute", "rawInput": input });
            if marked {
                call["_meta"] = json!({ "is_mcp_tool_call": true });
            }
            match told(call) {
                Ok(Some(Update::Tool(line))) => line,
                other => panic!("{other:?}"),
            }
        };
        let line = call(true);
        assert_eq!(line.name.as_deref(), Some("mcp__apivo__edit"));
        assert_eq!(line.input, Some(json!({ "changes": [] })));
        // A command may carry anything in its input.
        let line = call(false);
        assert_eq!((line.name, line.input), (None, Some(input.clone())));
    }

    #[test]
    fn an_unknown_kind_of_update_fails_alone_and_unknown_fields_are_passed_over() {
        let error = told(json!({ "sessionUpdate": "brand_new" })).unwrap_err();
        assert!(error.contains("brand_new"), "{error}");
        let text = json!({
            "sessionUpdate": "agent_message_chunk",
            "content": { "type": "text", "text": "xin chào 👋", "shine": true },
            "shine": true,
        });
        assert_eq!(told(text), Ok(Some(Update::Text("xin chào 👋".into()))));
        let call = json!({
            "sessionUpdate": "tool_call",
            "toolCallId": "t1",
            "title": "find",
            "kind": "levitate",
            "status": "in_progress",
            "rawInput": { "query": "orders" },
        });
        let Ok(Some(Update::Tool(line))) = told(call) else {
            panic!()
        };
        assert_eq!(line.status.as_deref(), Some("in_progress"));
        assert_eq!(line.input, Some(json!({ "query": "orders" })));
    }

    #[test]
    fn later_messages_about_a_call_only_replace_what_they_carry() {
        let mut call = ToolLine {
            id: "t".into(),
            title: Some("Read".into()),
            status: Some("pending".into()),
            ..ToolLine::default()
        };
        call.merge(ToolLine {
            id: "t".into(),
            status: Some("completed".into()),
            ..ToolLine::default()
        });
        assert_eq!(call.title.as_deref(), Some("Read"));
        assert_eq!(call.status.as_deref(), Some("completed"));
    }
}
