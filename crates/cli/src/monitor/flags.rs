//! Đưa những cờ `monitor create` và `monitor update` vào monitor.

use std::path::Path;

use anyhow::{Result, bail};
use s1post_store::{MonitorDoc, Workspace};

use super::{args::Settings, find};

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
pub fn apply(
    doc: &mut MonitorDoc,
    settings: &Settings,
    files: &Workspace,
) -> Result<Option<usize>> {
    let collection = settings.collection.as_deref();
    let collection = collection
        .map(|typed| find::collection(files, typed))
        .transpose()?;
    let items = settings.item.iter();
    let items: Vec<String> = items
        .map(|typed| find::item(files, collection.as_deref(), typed))
        .collect::<Result<_>>()?;
    let changed = !items.is_empty() || collection.is_some();
    if changed {
        doc.run.order = match items.len() {
            0 | 1 => vec![],
            _ => find::requests_in(files, &items),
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
        doc.run.environment = Some(find::environment(files, typed)?);
    }
    if let Some(cron) = &settings.schedule {
        doc.schedule.cron.clone_from(cron);
    }
    if let Some(zone) = &settings.timezone {
        doc.schedule.timezone.clone_from(zone);
    }
    if let Some(data) = &settings.data {
        doc.run.data = data_file(data, files.root())?;
        // Một lần chạy chỉ lấy dữ liệu từ một nơi.
        doc.run.rows = None;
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
