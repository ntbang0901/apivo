//! Tạo, sửa, tạm dừng, xóa và lấy lại monitor.

use std::path::Path;

use anyhow::{Context, Result, bail};
use s1post_store::{MonitorDoc, Workspace};
use serde_json::{Value, json};

use super::{
    args::{CreateArgs, DeleteArgs, OneArgs, Settings, UpdateArgs},
    run,
    session::{self, Session, id_of, name_of},
    show::{self, Time, line},
};
use crate::ask::{self, Answer};

fn millis(duration: std::time::Duration) -> u32 {
    u32::try_from(duration.as_millis()).unwrap_or(u32::MAX)
}

/// Đường dẫn trong workspace được ghi tương đối, để máy khác kéo về vẫn đúng.
fn data_file(typed: &str, root: &Path) -> Result<String> {
    if typed.is_empty() {
        return Ok(String::new());
    }
    let full = std::path::absolute(typed)?;
    let Ok(real) = full.canonicalize() else {
        bail!("không thấy file dữ liệu {typed}");
    };
    let root = root.canonicalize()?;
    let shown = real.strip_prefix(&root).unwrap_or(&real);
    Ok(shown.to_string_lossy().into_owned())
}

/// Đưa những cờ người dùng gõ vào monitor. Trả về số mục `-i` khi thứ được chạy đã đổi.
fn apply(doc: &mut MonitorDoc, settings: &Settings, files: &Workspace) -> Result<Option<usize>> {
    let collection = settings.collection.as_deref();
    let collection = collection
        .map(|typed| session::collection(files, typed))
        .transpose()?;
    let items = settings.item.iter();
    let items: Vec<String> = items
        .map(|typed| session::item(files, collection.as_deref(), typed))
        .collect::<Result<_>>()?;
    let changed = !items.is_empty() || collection.is_some();
    if changed {
        doc.run.order = match items.len() {
            0 | 1 => vec![],
            _ => session::requests_in(files, &items),
        };
        doc.targets = match items.is_empty() {
            true => collection.into_iter().collect(),
            false => items.clone(),
        };
    }
    if let Some(name) = &settings.name {
        doc.name.clone_from(name);
    }
    if let Some(typed) = &settings.environment {
        doc.run.environment = Some(session::environment(files, typed)?);
    }
    if let Some(cron) = &settings.schedule {
        doc.schedule.cron.clone_from(cron);
    }
    if let Some(zone) = &settings.timezone {
        doc.schedule.timezone.clone_from(zone);
    }
    if let Some(data) = &settings.data {
        doc.run.data = data_file(data, files.root())?;
    }
    doc.run.iterations = settings.iterations.or(doc.run.iterations);
    doc.run.retry_times = settings.retry.unwrap_or(doc.run.retry_times);
    if let Some(timeout) = settings.timeout {
        doc.run.timeout_ms = millis(timeout);
    }
    if let Some(delay) = settings.delay {
        doc.run.delay_ms = millis(delay);
    }
    // `false` là thôi đè lên cài đặt của app, không phải ép bật.
    if let Some(insecure) = settings.insecure {
        doc.send.verify_tls = insecure.then_some(false);
    }
    if let Some(block) = settings.block_redirects {
        doc.send.follow_redirects = block.then_some(false);
    }
    Ok(changed.then_some(items.len()))
}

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
