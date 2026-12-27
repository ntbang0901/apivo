//! Những thứ một lượt chạy sẽ cần mà không ai ngồi đó để đưa: câu hỏi, két, đăng nhập, biến.

use std::collections::{BTreeSet, HashSet};

use s1post_core::{Scopes, value_to_text};
use s1post_local::vault_name;
use s1post_model::{Collection, Event, Node};
use s1post_runner::items;
use serde_json::Value;

use super::{
    check::{CheckKind, CheckProblem, blocker, note},
    vault,
};
use crate::{
    ApiError,
    ctx::Ctx,
    domain::{
        run::Planned,
        vault::{VaultScripts, builds_names, items_named_in},
    },
    settings::ProxyMode,
};

fn locked_out(name: String) -> CheckProblem {
    let text = format!(
        "két đang khóa nên chưa lấy được \"{name}\". Cho monitor giữ một bản, hoặc bỏ mật khẩu két"
    );
    CheckProblem {
        names: vec![name],
        ..blocker(CheckKind::VaultLocked, text)
    }
}

pub(super) fn of_run(
    ctx: &Ctx,
    monitor: &str,
    planned: &[Planned],
    locked: bool,
) -> Result<Vec<CheckProblem>, ApiError> {
    let space = &ctx.space()?.id;
    let db = ctx.db();
    let mut found = vec![];
    let mut questions = BTreeSet::new();
    let mut vaulted = BTreeSet::new();
    let mut logins = BTreeSet::new();
    let mut unset = BTreeSet::new();
    let mut unallowed = BTreeSet::new();
    let mut scripted = BTreeSet::new();
    let never = ctx.settings().vault.scripts == VaultScripts::Never;
    let mut turned_off = false;
    for part in planned {
        let asked = part.ahead.questions.iter();
        questions.extend(
            asked
                .filter(|question| question.default.is_none())
                .map(|question| question.name.clone()),
        );
        vaulted.extend(part.ahead.vault.iter().map(|name| vault_name(name)));
        logins.extend(part.ahead.logins.iter().cloned());
        let scripts = scripts_of(&part.collection, &part.chosen);
        unset.extend(without_value(part, &scripts));
        for script in &scripts {
            let mut names = BTreeSet::new();
            items_named_in(&Value::String(script.clone()), &mut names);
            let uses_vault = !names.is_empty() || builds_names(script);
            scripted.extend(names.iter().map(|name| vault_name(name)));
            turned_off |= uses_vault && never;
            if uses_vault && !never && !db.allows_vault_script(space, &part.owner, script)? {
                unallowed.extend(names.iter().map(|name| vault_name(name)));
                if names.is_empty() {
                    unallowed.insert(String::new());
                }
            }
        }
    }
    for name in questions {
        let text = format!(
            "request hỏi \"{name}\" lúc gửi và không có giá trị điền sẵn, mà monitor không hỏi được ai"
        );
        found.push(CheckProblem {
            names: vec![name],
            ..blocker(CheckKind::Question, text)
        });
    }
    // Script hỏi một mục không có thì nhận "không có", nên chỉ két khóa mới chặn nó.
    for name in scripted.difference(&vaulted) {
        let item = db
            .vault_item(name)?
            .filter(|item| item.enabled && item.has_value);
        if let Some(item) = item
            && locked
            && vault::copied(ctx, space, monitor, &item)?.is_none()
        {
            found.push(locked_out(name.clone()));
        }
    }
    for name in vaulted {
        let item = db
            .vault_item(&name)?
            .filter(|item| item.enabled && item.has_value);
        let Some(item) = item else {
            let text =
                format!("két không có mục \"{name}\", hoặc mục đó đang tắt hay chưa có giá trị");
            found.push(CheckProblem {
                names: vec![name],
                ..blocker(CheckKind::VaultMissing, text)
            });
            continue;
        };
        if locked && vault::copied(ctx, space, monitor, &item)?.is_none() {
            found.push(locked_out(name));
        }
    }
    if turned_off {
        let text = "có script dùng két, mà script đang bị cấm dùng két trong Cài đặt > Két bí mật";
        found.push(blocker(CheckKind::Script, text));
    }
    if !unallowed.is_empty() {
        let names: Vec<String> = unallowed
            .into_iter()
            .filter(|name| !name.is_empty())
            .collect();
        let text = "có script dùng két mà chưa được luôn cho phép. Mở app, gửi request đó một lần rồi chọn Luôn cho phép";
        found.push(CheckProblem {
            names,
            ..blocker(CheckKind::Script, text)
        });
    }
    if !logins.is_empty() {
        let names: Vec<String> = logins.into_iter().collect();
        let text = format!(
            "{} cần đăng nhập trên trình duyệt. Token hết hạn mà không tự làm mới được thì monitor bị chặn",
            names.join(", ")
        );
        found.push(note(CheckKind::Login, text, names));
    }
    if !unset.is_empty() {
        let names: Vec<String> = unset.into_iter().collect();
        let text = format!("chưa có giá trị cho: {}", names.join(", "));
        found.push(note(CheckKind::Variable, text, names));
    }
    if let Some(proxy) = terminal_proxy(ctx) {
        found.push(note(CheckKind::Proxy, proxy, vec![]));
    }
    Ok(found)
}

/// Mọi script chạy cùng những request được chọn.
fn scripts_of(collection: &Collection, chosen: &HashSet<String>) -> Vec<String> {
    fn written(events: &[Event], found: &mut Vec<String>) {
        let running = events.iter().filter(|event| !event.disabled);
        let sources = running.map(|event| &event.source);
        found.extend(sources.filter(|source| !source.trim().is_empty()).cloned());
    }
    fn walk(nodes: &[Node], chosen: &HashSet<String>, found: &mut Vec<String>) -> bool {
        let mut any = false;
        for node in nodes {
            match node {
                Node::Folder(folder) => {
                    if walk(&folder.nodes, chosen, found) {
                        written(&folder.events, found);
                        any = true;
                    }
                }
                Node::Item(item) => {
                    if item.id.as_ref().is_some_and(|id| chosen.contains(id)) {
                        written(&item.events, found);
                        any = true;
                    }
                }
            }
        }
        any
    }
    let mut found = vec![];
    walk(&collection.nodes, chosen, &mut found);
    written(&collection.events, &mut found);
    found
}

/// Tên biến mà request dùng nhưng không nơi nào cho giá trị. Script có nhắc tới tên đó thì coi như nó
/// sẽ đặt, vì báo nhầm khiến người dùng thôi đọc cả danh sách.
fn without_value(part: &Planned, scripts: &[String]) -> BTreeSet<String> {
    let value_of = |name: &str| -> Option<String> {
        let Scopes {
            environment,
            collection,
            globals,
            ..
        } = &part.scopes;
        let mut layers = part.data.iter().chain([environment, collection, globals]);
        let found = layers.find_map(|scope| scope.find(name))?;
        let value = value_to_text(&found.value);
        let empty_secret = value.is_empty() && found.kind.as_deref() == Some("secret");
        (!empty_secret).then_some(value)
    };
    let mut missing = vec![];
    for item in items(&part.collection) {
        if item.id.as_ref().is_some_and(|id| part.chosen.contains(id)) {
            item.request.resolve(&value_of, &mut missing);
        }
    }
    let from_elsewhere = |name: &str| {
        name.starts_with(['$', '?'])
            || name.contains([':', '(', ' '])
            || scripts.iter().any(|script| script.contains(name))
    };
    missing
        .into_iter()
        .filter(|name| !from_elsewhere(name))
        .collect()
}

fn terminal_proxy(ctx: &Ctx) -> Option<String> {
    if ctx.settings().proxy.mode != ProxyMode::System {
        return None;
    }
    let name = [
        "HTTPS_PROXY",
        "HTTP_PROXY",
        "ALL_PROXY",
        "https_proxy",
        "http_proxy",
        "all_proxy",
    ]
    .into_iter()
    .find(|name| std::env::var_os(name).is_some_and(|value| !value.is_empty()))?;
    Some(format!(
        "proxy đang lấy từ biến {name} của terminal, lượt chạy nền không thấy nó. Đặt proxy trong Cài đặt"
    ))
}
