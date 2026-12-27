//! Bản chép mục két mà một monitor giữ riêng, để chạy được khi két đang khóa.

use anyhow::{Result, bail};
use serde_json::json;

use super::{
    args::VaultArgs,
    scripts,
    session::{self, Session, id_of, name_of},
    show::{self, line},
};
use crate::ask::{self, Answer};

pub async fn vault(session: &Session, args: &VaultArgs) -> Result<u8> {
    if args.allow_scripts {
        return scripts::allow(session, args).await;
    }
    if args.revoke_scripts {
        return scripts::revoke(session, args).await;
    }
    let monitor = session.monitor(&args.one.monitor, false).await?;
    let (id, name) = (id_of(&monitor), name_of(&monitor));
    if args.forget {
        let params = json!({ "id": id });
        session.call("monitor.forgetVault", params).await?;
        return done(
            args,
            id,
            &[],
            &format!("\"{name}\" không còn giữ bản nào của két."),
        );
    }
    session::unlock(&session.app).await?;
    let state = session.call("vault.state", json!({})).await?;
    if state["locked"] == true {
        bail!("két đang khóa. Đặt mật khẩu két vào S1POST_VAULT_PASSWORD rồi chạy lại");
    }
    let count = args.keep.len();
    if !args.yes {
        let question = format!(
            "Bản chép này mở được mà không cần mật khẩu két. Ai đọc được thư mục dữ liệu của app trên \
             máy này thì cũng lấy được {count} mục đó. Gõ c để giữ: "
        );
        match ask::line(&question).await {
            Answer::Typed(typed) if matches!(typed.trim(), "c" | "có" | "y" | "yes") => {}
            Answer::Nobody => bail!("không hỏi được ở đây, thêm --yes để giữ"),
            _ => {
                line("Không giữ gì.")?;
                return Ok(0);
            }
        }
    }
    let params = json!({ "id": id, "names": args.keep });
    session.call("monitor.allowVault", params).await?;
    let said = format!("\"{name}\" giữ riêng một bản của {}.", args.keep.join(", "));
    done(args, id, &args.keep, &said)
}

fn done(args: &VaultArgs, id: &str, kept: &[String], said: &str) -> Result<u8> {
    match args.one.json {
        true => show::json(&json!({ "id": id, "kept": kept }))?,
        false => line(said)?,
    }
    Ok(0)
}
