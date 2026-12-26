//! Lệnh `s1post secret`: két bí mật của máy, dùng chung với app. Không lệnh nào in giá trị ra.

use std::{
    io::{self, IsTerminal, Write},
    sync::Arc,
};

use anyhow::{Context, Result, anyhow, bail};
use s1post_local::{DbError, NewVaultItem, VaultItem, check_vault_name, vault_name};
use s1post_runner::{HostRule, VAULT_PREFIX};
use serde_json::{Value, json};

use crate::{
    args::{CreateSecretArgs, ListSecretsArgs, SecretCommand},
    ask::{Answer, hidden},
    interrupt::Interrupt,
    output::print,
    text::clean,
    vault,
};

/// Trả về mã thoát.
pub async fn run(command: SecretCommand) -> Result<u8> {
    match command {
        SecretCommand::Create(args) => create(args).await,
        SecretCommand::List(args) => list(&args),
    }
}

/// Chỉ ID ra stdout, để script khác dùng tiếp được.
async fn create(args: CreateSecretArgs) -> Result<u8> {
    let name = vault_name(&args.name);
    check_vault_name(&name).map_err(|reason| anyhow!(reason))?;
    let rules = HostRule::list(&args.domain).map_err(|reason| anyhow!(reason))?;
    let db = Arc::new(vault::open_or_create()?);
    if db.vault_item(&name)?.is_some() {
        return Err(DbError::NameTaken(name).into());
    }
    let Some(value) = value(&name).await? else {
        return Ok(Interrupt::Key.code());
    };
    let key = vault::unlock(&db).await?;
    let new = NewVaultItem {
        name: name.clone(),
        value: Some(value),
        note: args.note.unwrap_or_default(),
        domains: rules.iter().map(HostRule::to_string).collect(),
        enabled: true,
    };
    let id = db.add_vault_item(&key, &new)?;
    let _ = writeln!(
        io::stderr(),
        "Đã cất \"{name}\" vào két. Dùng trong request bằng {{{{{VAULT_PREFIX}{name}}}}}"
    );
    print(format!("{id}\n").as_bytes())?;
    Ok(0)
}

/// `None` khi người dùng thôi.
async fn value(name: &str) -> Result<Option<String>> {
    if io::stdin().is_terminal() {
        return match hidden(&format!("Giá trị của \"{name}\": ")).await {
            Answer::Typed(value) if value.is_empty() => bail!("chưa nhập giá trị nào"),
            Answer::Typed(value) => Ok(Some(value)),
            Answer::Cancelled => Ok(None),
            Answer::Nobody => bail!("không hỏi được ở đây, hãy đưa giá trị vào qua stdin"),
        };
    }
    let text = io::read_to_string(io::stdin()).context("không đọc được giá trị từ stdin")?;
    // `echo` và phần lớn chương trình thêm một dấu xuống dòng không thuộc về giá trị.
    let value = text.strip_suffix('\n').unwrap_or(&text);
    let value = value.strip_suffix('\r').unwrap_or(value);
    if value.is_empty() {
        bail!("stdin không có gì. Đưa giá trị vào qua stdin, hoặc chạy ở terminal để được hỏi");
    }
    Ok(Some(value.to_owned()))
}

/// Tên không phải bí mật nên xem được cả khi két khóa, như trong app.
fn list(args: &ListSecretsArgs) -> Result<u8> {
    let items = vault::open()?.map_or(Ok(vec![]), |db| db.vault_items())?;
    if args.json {
        let all: Vec<Value> = items.iter().map(view).collect();
        print(format!("{:#}\n", Value::from(all)).as_bytes())?;
    } else if items.is_empty() {
        let _ = writeln!(
            io::stderr(),
            "Két đang trống. Thêm bằng: s1post secret create <TÊN>"
        );
    } else {
        print(table(&items).as_bytes())?;
    }
    Ok(0)
}

fn view(item: &VaultItem) -> Value {
    json!({
        "id": item.id,
        "name": item.name,
        "note": item.note,
        "domains": item.domains,
        "enabled": item.enabled,
        "hasValue": item.has_value,
        "usedAt": item.used_at,
        "updatedAt": item.updated_at,
    })
}

fn table(items: &[VaultItem]) -> String {
    let mut rows = vec![["TÊN", "GỬI TỚI", "TRẠNG THÁI", "ID"].map(str::to_owned)];
    rows.extend(items.iter().map(|item| {
        let hosts = if item.domains.is_empty() {
            "máy nào cũng được".to_owned()
        } else {
            item.domains.join(", ")
        };
        let state = match (item.enabled, item.has_value) {
            (true, true) => "dùng được",
            (true, false) => "chưa có giá trị",
            (false, _) => "đang tắt",
        };
        [
            clean(&item.name).into_owned(),
            hosts,
            state.to_owned(),
            item.id.clone(),
        ]
    }));
    let widths = [0, 1, 2].map(|column| {
        let all = rows
            .iter()
            .map(|row: &[String; 4]| row[column].chars().count());
        all.max().unwrap_or_default()
    });
    let lines = rows.iter().map(|[name, hosts, state, id]| {
        format!(
            "{name:0$}  {hosts:1$}  {state:2$}  {id}\n",
            widths[0], widths[1], widths[2]
        )
    });
    lines.collect()
}
