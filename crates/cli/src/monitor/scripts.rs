//! Cho script của một monitor đọc két, hay thu lại quyền đó, khi không có hộp thoại nào để bấm.

use anyhow::{Result, bail};
use serde_json::{Value, json};

use super::{
    args::VaultArgs,
    session::{Session, id_of, name_of},
    show::{self, line},
};
use crate::{
    ask::{self, Answer},
    text::clean,
};

/// Mọi script monitor chạy có đụng tới két, kèm việc đã được cho phép chưa.
pub async fn of(session: &Session, monitor: &str) -> Result<Vec<Value>> {
    let params = json!({ "id": monitor });
    match session.call("monitor.vaultScripts", params).await? {
        Value::Array(all) => Ok(all),
        _ => Ok(vec![]),
    }
}

pub fn is_waiting(script: &Value) -> bool {
    script["allowed"] != true
}

fn listed(script: &Value) -> Result<()> {
    let names = script["names"].as_array().into_iter().flatten();
    let names: Vec<String> = names.map(show::text).collect();
    let reads = match names.is_empty() {
        true => "mục có tên ghép lúc chạy".into(),
        false => names.join(", "),
    };
    line(&format!(
        "Script của \"{}\" dùng két: {reads}",
        show::text(&script["place"])
    ))?;
    let source = script["source"].as_str().unwrap_or_default();
    for one in clean(source).lines() {
        line(&format!("    {one}"))?;
    }
    Ok(())
}

pub async fn allow(session: &Session, args: &VaultArgs) -> Result<u8> {
    if args.one.json && !args.yes {
        bail!("--json không in script ra để đọc. Xem không kèm --json, rồi thêm --yes để cho phép");
    }
    let monitor = session.monitor(&args.one.monitor, false).await?;
    let (id, name) = (id_of(&monitor), name_of(&monitor));
    let mut waiting = of(session, id).await?;
    waiting.retain(is_waiting);
    if waiting.is_empty() {
        return done(args, id, &waiting, "Không có script nào đang chờ cho phép.");
    }
    if !args.one.json {
        for script in &waiting {
            listed(script)?;
        }
    }
    if !args.yes {
        let question = "Cho phép rồi thì các script này đọc được két mà không hỏi, cả khi gửi tay trong \
                        app. Script đổi thì phải cho phép lại. Gõ c để cho phép: ";
        match ask::line(question).await {
            Answer::Typed(typed) if matches!(typed.trim(), "c" | "có" | "y" | "yes") => {}
            Answer::Nobody => bail!("không hỏi được ở đây, đọc script rồi thêm --yes để cho phép"),
            _ => {
                line("Không cho phép gì.")?;
                return Ok(0);
            }
        }
    }
    let sources: Vec<&Value> = waiting.iter().map(|script| &script["source"]).collect();
    let params = json!({ "id": id, "sources": sources });
    session.call("monitor.allowScripts", params).await?;
    let said = format!("Đã cho phép. \"{name}\" chạy được những script đó.");
    done(args, id, &waiting, &said)
}

/// Quyền được cho theo collection, nên thu hồi là thu của cả collection.
pub async fn revoke(session: &Session, args: &VaultArgs) -> Result<u8> {
    let monitor = session.monitor(&args.one.monitor, false).await?;
    let id = id_of(&monitor);
    let mut allowed = of(session, id).await?;
    allowed.retain(|script| !is_waiting(script));
    let mut owners: Vec<(&str, String)> = vec![];
    for script in &allowed {
        let owner = script["owner"].as_str().unwrap_or_default();
        if !owners.iter().any(|(known, _)| *known == owner) {
            owners.push((owner, show::text(&script["owner_name"])));
        }
    }
    if owners.is_empty() {
        return done(args, id, &allowed, "Chưa script nào được cho phép.");
    }
    for (owner, _) in &owners {
        let params = json!({ "workspace": session.workspace, "owner": owner });
        session.call("vault.revoke", params).await?;
    }
    let names: Vec<&str> = owners.iter().map(|(_, name)| name.as_str()).collect();
    let said = format!(
        "Script trong {} không còn được đọc két khi chưa hỏi, cả khi gửi tay trong app.",
        names.join(", ")
    );
    done(args, id, &allowed, &said)
}

fn done(args: &VaultArgs, id: &str, scripts: &[Value], said: &str) -> Result<u8> {
    match args.one.json {
        true => show::json(&json!({ "id": id, "scripts": scripts }))?,
        false => line(said)?,
    }
    Ok(0)
}
