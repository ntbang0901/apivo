//! Tạo, sửa, tạm dừng, xóa và lấy lại monitor.

use anyhow::{Context, Result, bail};
use s1post_store::MonitorDoc;
use serde_json::{Value, json};

use super::{
    args::{CreateArgs, DeleteArgs, OneArgs, Settings, UpdateArgs},
    flags::apply,
    run,
    session::{Session, id_of, name_of, unreadable},
    show::{self, Time, line},
};
use crate::ask::{self, Answer};

/// Lịch chạy được tới đâu trên máy này, để người tạo không tưởng là nó chạy cả khi máy ngủ.
async fn when_it_runs(session: &Session, monitor: &Value, time: Time) -> Result<()> {
    if monitor["schedule"]["cron"]
        .as_str()
        .unwrap_or_default()
        .is_empty()
    {
        return line("Lịch để trống nên chỉ chạy khi được gọi.");
    }
    if monitor["enabled"] != true {
        return line("Chưa chạy theo lịch trên máy này. Bật bằng: s1post monitor resume");
    }
    line(&format!("Lượt tới: {}", time.of(&monitor["nextAt"])))?;
    let background = session.call("background.status", json!({})).await?;
    line(match background["on"] == true {
        true => "Máy phải đang thức thì lịch mới chạy.",
        false => {
            "Lịch chỉ chạy khi app đang mở. Muốn chạy cả khi đã đóng app: s1post monitor background on"
        }
    })
}

pub async fn create(session: &Session, args: CreateArgs, time: Time) -> Result<u8> {
    let files = session.files()?;
    let mut doc = MonitorDoc::default();
    apply(&mut doc, &args.settings, &files)?;
    let Some(first) = doc.targets.first() else {
        bail!("chọn thứ monitor chạy bằng --collection hoặc -i");
    };
    if doc.name.is_empty() {
        files.get(first)?.doc.name().clone_into(&mut doc.name);
    }
    let params = json!({ "doc": doc, "enable": !args.disabled });
    let saved = session.call("monitor.save", params).await?;
    if !args.json {
        let path = show::text(&saved["path"]);
        line(&format!(
            "Đã tạo monitor \"{}\" ({}), ghi ở {path}",
            name_of(&saved),
            id_of(&saved)
        ))?;
        when_it_runs(session, &saved, time).await?;
    }
    let point = match args.no_run_now {
        true => None,
        false => Some(run::once(session, id_of(&saved), None).await?),
    };
    if args.json {
        show::json(&json!({ "monitor": saved, "run": point }))?;
    } else if let Some(point) = &point {
        line("Chạy thử một lượt:")?;
        run::report(&files, point)?;
    }
    Ok(point.as_ref().map_or(0, run::code))
}

pub async fn update(session: &Session, args: UpdateArgs) -> Result<u8> {
    let UpdateArgs {
        one,
        settings,
        clear_items,
        clear_environment,
    } = args;
    if settings == Settings::default() && !clear_items && !clear_environment {
        bail!("chưa nói cần sửa gì. Xem các cờ bằng: s1post monitor update --help");
    }
    let monitor = session.monitor(&one.monitor, false).await?;
    if let Some(problem) = unreadable(&monitor) {
        bail!("file của monitor không đọc được nên chưa sửa được: {problem}");
    }
    let params = json!({ "id": id_of(&monitor) });
    let file = session.call("monitor.read", params).await?;
    let mut doc: MonitorDoc =
        serde_json::from_value(file["doc"].clone()).context("không đọc được monitor")?;
    let files = session.files()?;
    let mut picked = apply(&mut doc, &settings, &files)?;
    if clear_items && settings.collection.is_none() {
        let first = doc
            .targets
            .first()
            .context("monitor này không còn gì để chạy")?;
        let top = files.lineage(first);
        let top = top
            .last()
            .context("thứ monitor chạy không còn nữa")?
            .id
            .clone();
        doc.targets = vec![top];
        doc.run.order = vec![];
        picked = Some(0);
    }
    if clear_environment {
        doc.run.environment = None;
    }
    // Không đổi thứ được chạy thì giữ nguyên danh sách request đã chốt.
    let pin = match picked {
        Some(items) => Some(items > 1),
        None => doc.known.is_empty().then_some(false),
    };
    let params = json!({
        "id": id_of(&monitor),
        "doc": doc,
        "revision": file["revision"],
        "pin": pin,
    });
    let saved = session.call("monitor.save", params).await?;
    match one.json {
        true => show::json(&saved)?,
        false => line(&format!("Đã sửa monitor \"{}\"", name_of(&saved)))?,
    }
    Ok(0)
}

pub async fn enable(session: &Session, args: &OneArgs, on: bool) -> Result<u8> {
    let monitor = session.monitor(&args.monitor, false).await?;
    let params = json!({ "id": id_of(&monitor), "on": on });
    let saved = session.call("monitor.enable", params).await?;
    if args.json {
        show::json(&saved)?;
    } else if !on {
        line(&format!(
            "Đã tạm dừng \"{}\" trên máy này. Máy khác dùng chung workspace không đổi.",
            name_of(&saved)
        ))?;
    } else if let Some(problem) = unreadable(&saved) {
        line(&format!(
            "Đã bật \"{}\", nhưng file của nó không đọc được nên chưa chạy được: {problem}",
            name_of(&saved)
        ))?;
    } else if saved["schedule"]["cron"]
        .as_str()
        .unwrap_or_default()
        .is_empty()
    {
        line(&format!(
            "Đã bật \"{}\", nhưng lịch để trống nên nó chỉ chạy khi được gọi.",
            name_of(&saved)
        ))?;
    } else {
        line(&format!(
            "\"{}\" chạy theo lịch trên máy này.",
            name_of(&saved)
        ))?;
    }
    Ok(0)
}

pub async fn delete(session: &Session, args: &DeleteArgs) -> Result<u8> {
    let monitor = session.monitor(&args.one.monitor, true).await?;
    let name = name_of(&monitor);
    if !monitor["removedAt"].is_null() {
        line(&format!("\"{name}\" đã xóa rồi."))?;
        return Ok(0);
    }
    if !args.yes {
        match ask::line(&format!("Xóa monitor \"{name}\"? Gõ c để xóa: ")).await {
            Answer::Typed(typed) if matches!(typed.trim(), "c" | "có" | "y" | "yes") => {}
            Answer::Nobody => bail!("không hỏi được ở đây, thêm --yes để xóa"),
            _ => {
                line("Không xóa gì.")?;
                return Ok(0);
            }
        }
    }
    let params = json!({ "id": id_of(&monitor) });
    session.call("monitor.remove", params).await?;
    match args.one.json {
        true => show::json(&json!({ "id": id_of(&monitor), "removed": true }))?,
        false => line(&format!(
            "Đã xóa \"{name}\". Lấy lại bằng: s1post monitor restore {}",
            id_of(&monitor)
        ))?,
    }
    Ok(0)
}

pub async fn restore(session: &Session, args: &OneArgs) -> Result<u8> {
    let monitor = session.removed_monitor(&args.monitor).await?;
    let params = json!({ "id": id_of(&monitor) });
    let saved = session.call("monitor.restore", params).await?;
    match args.json {
        true => show::json(&saved)?,
        false => line(&format!(
            "Monitor \"{}\" đã có lại, {} trên máy này.",
            name_of(&saved),
            show::state(&saved)
        ))?,
    }
    Ok(0)
}
