//! `s1post env` và `s1post globals`: biến của environment và biến toàn cục.

use std::io::{self, IsTerminal};

use anyhow::{Result, anyhow, bail};
use s1post_core::value_to_text;
use s1post_exchange::looks_secret;
use s1post_shared::values::secret_owner;
use s1post_store::{Doc, EnvironmentDoc, GLOBALS, Kind, Place, VariableDoc};
use serde_json::json;

use super::{find, guard, out::Out, space::Space, trash};
use crate::{
    args::{EnvCommand, GlobalsCommand, SetArgs},
    ask::{Answer, hidden},
    fail::{Code, Fail},
};

mod show;

use show::{get, list, seen};

pub async fn env(command: EnvCommand, space: &mut Space, out: &Out) -> Result<u8> {
    match command {
        EnvCommand::List { filter } => list(space, out, filter.as_deref())?,
        EnvCommand::Get { env, name } => {
            let id = environment(space, &env)?;
            get(space, out, &id, name.as_deref())?;
        }
        EnvCommand::Create {
            name,
            values,
            extends,
            description,
            color,
            careful,
            confirm_changes,
            plain,
            force,
        } => {
            let extends = match extends {
                Some(key) => Some(environment(space, &key)?),
                None => None,
            };
            let mut doc = EnvironmentDoc {
                name: find::normal(&name),
                description: description.unwrap_or_default(),
                color: color.unwrap_or_default(),
                careful: careful || confirm_changes,
                confirm_changes,
                extends,
                ..EnvironmentDoc::default()
            };
            create(space, out, &mut doc, &values, plain, force)?;
        }
        EnvCommand::Set { env, change } => {
            let id = environment(space, &env)?;
            set(space, out, &id, change).await?;
        }
        EnvCommand::Unset { env, names } => {
            let id = environment(space, &env)?;
            unset(space, out, &id, &names)?;
        }
        EnvCommand::Delete { env } => {
            let id = environment(space, &env)?;
            let entry = space.files.get(&id)?;
            let view = find::view(&space.files, entry);
            let name = entry.doc.name().to_owned();
            out.confirm(&format!("Xóa environment \"{name}\"?")).await?;
            let place = trash::throw(space, &[id])?;
            out.emit(&json!({"deleted": view}), || {
                format!("Đã xóa environment \"{name}\". {place}")
            })?;
        }
    }
    Ok(0)
}

pub async fn globals(command: GlobalsCommand, space: &mut Space, out: &Out) -> Result<u8> {
    match command {
        GlobalsCommand::Get { name } => get(space, out, GLOBALS, name.as_deref())?,
        GlobalsCommand::Set { change } => set(space, out, GLOBALS, change).await?,
        GlobalsCommand::Unset { names } => unset(space, out, GLOBALS, &names)?,
    }
    Ok(0)
}

pub fn environment(space: &Space, key: &str) -> Result<String> {
    let entry = find::item(&space.files, key, &[Kind::Environment], "environment")?;
    Ok(entry.id.clone())
}

fn read(space: &Space, id: &str) -> Result<(EnvironmentDoc, String)> {
    let entry = space.files.get(id)?;
    if let Some(problem) = &entry.problem {
        let file = find::relative(&space.files, &entry.path);
        bail!("{file}: {}", problem.message);
    }
    match entry.doc.as_ref() {
        Doc::Environment(doc) => Ok((doc.clone(), entry.revision.clone())),
        _ => Err(anyhow!("đây không phải environment")),
    }
}

/// `--plain` là đã nói rõ đây không phải bí mật, nên không cần nhắc lại sau khi ghi. Workspace đang
/// chặn thì vẫn từ chối.
fn save(space: &mut Space, id: &str, doc: EnvironmentDoc, revision: &str) -> Result<()> {
    let doc = Doc::Environment(doc);
    guard::check(space, id, &doc)?;
    space.files.save(id, doc, Some(revision))?;
    Ok(())
}

fn pair(text: &str) -> Result<(String, String)> {
    match text.split_once('=') {
        Some((name, value)) if !name.trim().is_empty() => {
            Ok((find::normal(name), value.to_owned()))
        }
        // Không chép lại chữ đã gõ, vì nó có thể chính là giá trị bí mật.
        _ => Err(Fail::usage("mỗi biến cần dạng TÊN=GIÁ TRỊ").into()),
    }
}

fn is_vault_pointer(value: &str) -> bool {
    VariableDoc::new("", value).vault_item().is_some()
}

/// File của workspace được commit lên Git, nên thứ trông như bí mật chỉ vào đó khi được bảo.
fn check_plain(name: &str, value: &str, plain: bool) -> Result<()> {
    if plain || value.is_empty() || is_vault_pointer(value) || !looks_secret(name, value) {
        return Ok(());
    }
    Err(Fail::refused(format!(
        "{name} trông như bí mật nên chưa ghi gì. Đặt bằng s1post env set <ENV> {name} --secret (giá trị đưa qua stdin), hoặc thêm --plain nếu nó không phải bí mật"
    ))
    .into())
}

/// Biến được dùng khi có nhiều biến cùng tên: biến đang bật đứng sau cùng.
fn current(variables: &[VariableDoc], name: &str) -> Option<usize> {
    let same = variables.iter().enumerate();
    let same = same.filter(|(_, one)| find::normal(&one.name) == name);
    same.max_by_key(|(at, one)| (one.enabled, *at))
        .map(|(at, _)| at)
}

fn create(
    space: &mut Space,
    out: &Out,
    doc: &mut EnvironmentDoc,
    values: &[String],
    plain: bool,
    force: bool,
) -> Result<()> {
    if doc.name.is_empty() {
        bail!("tên environment không được để trống");
    }
    let wanted = find::folded(&doc.name);
    let taken: Vec<String> = space
        .files
        .environments()
        .iter()
        .filter(|id| {
            let entry = space.files.get(id);
            entry.is_ok_and(|entry| find::folded(entry.doc.name()) == wanted)
        })
        .cloned()
        .collect();
    let replaces = force && taken.len() == 1;
    if !taken.is_empty() && !replaces {
        let message = format!("đã có environment tên \"{}\"", doc.name);
        return Err(Fail::new(Code::Conflict, message).into());
    }
    for text in values {
        let (name, value) = pair(text)?;
        check_plain(&name, &value, plain)?;
        doc.variables.push(VariableDoc::new(name, value));
    }
    let (id, done) = match taken.first() {
        Some(id) => {
            replace(space, id, doc.clone())?;
            (id.clone(), "thay")
        }
        None => {
            let place = Place {
                parent: None,
                index: None,
            };
            let doc = Doc::Environment(doc.clone());
            guard::check(space, "", &doc)?;
            (space.files.add(doc, &place)?, "tạo")
        }
    };
    let entry = space.files.get(&id)?;
    out.emit(&find::view(&space.files, entry), || {
        let file = find::relative(&space.files, &entry.path);
        format!("Đã {done} environment \"{}\" ({file})", doc.name)
    })
}

/// Bản mới thay hết bản cũ, nên giá trị riêng và bí mật máy này giữ cho bản cũ cũng bỏ. Để lại thì
/// chúng vẫn thắng giá trị vừa ghi.
fn replace(space: &mut Space, id: &str, doc: EnvironmentDoc) -> Result<()> {
    let (old, revision) = read(space, id)?;
    let gone: Vec<String> = seen(space, id, &old.variables)?
        .into_iter()
        .map(|one| one.name)
        .collect();
    save(space, id, doc, &revision)?;
    forget(space, id, &gone)
}

fn forget(space: &Space, id: &str, names: &[String]) -> Result<()> {
    if let Some(db) = space.db()? {
        let workspace = space.local_id(db)?;
        for name in names {
            db.remove_secret(&secret_owner(workspace, id), name)?;
            db.forget_local_value(workspace, id, name)?;
        }
    }
    Ok(())
}

/// Giá trị bí mật gõ ở terminal hoặc đưa qua stdin, không bao giờ qua dòng lệnh.
async fn secret_value(name: &str) -> Result<String> {
    let value = if io::stdin().is_terminal() {
        match hidden(&format!("Giá trị của \"{name}\": ")).await {
            Answer::Typed(value) => value,
            Answer::Cancelled => return Err(Fail::refused("đã thôi, chưa làm gì").into()),
            Answer::Nobody => return Err(Fail::usage("hãy đưa giá trị vào qua stdin").into()),
        }
    } else {
        let text = io::read_to_string(io::stdin())?;
        // `echo` và phần lớn chương trình thêm một dấu xuống dòng không thuộc về giá trị.
        let value = text.strip_suffix('\n').unwrap_or(&text);
        value.strip_suffix('\r').unwrap_or(value).to_owned()
    };
    if value.is_empty() {
        let message = "chưa có giá trị nào. Đưa giá trị vào qua stdin, hoặc chạy ở terminal";
        return Err(Fail::usage(message).into());
    }
    Ok(value)
}

async fn set(space: &mut Space, out: &Out, id: &str, change: SetArgs) -> Result<()> {
    let (mut doc, revision) = read(space, id)?;
    let before = doc.clone();
    let mut wanted = vec![];
    for text in &change.values {
        if change.secret || change.vault.is_some() {
            if text.contains('=') {
                return Err(Fail::usage(
                    "chỉ ghi tên biến. Giá trị bí mật không gõ trên dòng lệnh, vì lịch sử shell giữ lại",
                )
                .into());
            }
            wanted.push((find::normal(text), None));
        } else {
            let (name, value) = pair(text)?;
            let secret = current(&doc.variables, &name).is_some_and(|at| doc.variables[at].secret);
            if secret && !is_vault_pointer(&value) {
                return Err(Fail::refused(format!(
                    "{name} là biến bí mật. Thêm --secret và đưa giá trị qua stdin"
                ))
                .into());
            }
            check_plain(&name, &value, change.plain)?;
            wanted.push((name, Some(value)));
        }
    }
    if change.secret && wanted.len() > 1 && !io::stdin().is_terminal() {
        return Err(Fail::usage("qua stdin chỉ đặt được một biến bí mật mỗi lần").into());
    }
    let pointer = change.vault.as_ref().map(|item| {
        let name = item.trim();
        format!("{{{{vault:{name}}}}}")
    });
    for (name, value) in &wanted {
        // Cất vào kho trước, để không có lúc nào giá trị đã rời file mà chưa được giữ ở đâu.
        if change.secret {
            let secret = secret_value(name).await?;
            let db = space.keeper()?;
            space.remember(db)?;
            space.values(db)?.set(id, name, &secret.into(), true)?;
            db.forget_local_value(space.local_id(db)?, id, name)?;
        }
        let at = current(&doc.variables, name).unwrap_or_else(|| {
            doc.variables.push(VariableDoc {
                name: name.clone(),
                ..VariableDoc::default()
            });
            doc.variables.len() - 1
        });
        let variable = &mut doc.variables[at];
        if change.secret {
            variable.secret = true;
            variable.value = None;
        } else if let Some(pointer) = &pointer {
            variable.secret = true;
            variable.value = Some(pointer.clone().into());
        } else if let Some(value) = value {
            // Giữ nguyên số và true, false khi chữ gõ vào không đổi gì.
            if variable.value.as_ref().map(value_to_text).as_ref() != Some(value) {
                variable.value = Some(value.clone().into());
            }
        }
        if let Some(text) = &change.description {
            variable.description.clone_from(text);
        }
        variable.enabled = change.enable || (variable.enabled && !change.disable);
    }
    if doc != before {
        save(space, id, doc, &revision)?;
    }
    if !change.secret
        && let Some(db) = space.db()?
    {
        let workspace = space.local_id(db)?;
        for (name, value) in &wanted {
            // Giá trị trong kho thắng lời chỉ tới két, nên để lại thì két không được dùng.
            if pointer.is_some() || value.as_deref().is_some_and(is_vault_pointer) {
                db.remove_secret(&secret_owner(workspace, id), name)?;
            }
            if change.forget_local {
                db.forget_local_value(workspace, id, name)?;
            } else if pointer.is_none() && db.local_value(workspace, id, name)?.is_some() {
                out.note(&format!(
                    "Lưu ý: máy này đang giữ giá trị riêng của {name} và giá trị đó vẫn được dùng. Thêm --forget-local để bỏ"
                ));
            }
        }
    }
    let names: Vec<&str> = wanted.iter().map(|(name, _)| name.as_str()).collect();
    out.emit(&json!({"set": names}), || {
        format!("Đã đặt {}", names.join(", "))
    })
}

fn unset(space: &mut Space, out: &Out, id: &str, names: &[String]) -> Result<()> {
    let (mut doc, revision) = read(space, id)?;
    let known = seen(space, id, &doc.variables)?;
    let wanted: Vec<String> = names.iter().map(|name| find::normal(name)).collect();
    let unknown: Vec<&str> = wanted
        .iter()
        .filter(|name| !known.iter().any(|one| find::normal(&one.name) == **name))
        .map(String::as_str)
        .collect();
    if !unknown.is_empty() {
        let message = format!("không có biến {}, chưa bỏ biến nào", unknown.join(", "));
        return Err(Fail::not_found(message).into());
    }
    let is_wanted = |name: &str| wanted.contains(&find::normal(name));
    let before = doc.variables.len();
    let gone: Vec<String> = known
        .iter()
        .filter(|one| is_wanted(&one.name))
        .map(|one| one.name.clone())
        .collect();
    doc.variables.retain(|one| !is_wanted(&one.name));
    if doc.variables.len() != before {
        save(space, id, doc, &revision)?;
    }
    forget(space, id, &gone)?;
    out.emit(&json!({"removed": wanted}), || {
        format!("Đã bỏ {}", wanted.join(", "))
    })
}
