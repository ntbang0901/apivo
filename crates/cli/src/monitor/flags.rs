//! Applies the `monitor create` and `monitor update` flags to a monitor.

use std::path::Path;

use anyhow::{Result, bail};
use s1post_store::{MonitorDoc, Workspace};

use super::{args::Settings, find};

fn millis(duration: std::time::Duration) -> u32 {
    u32::try_from(duration.as_millis()).unwrap_or(u32::MAX)
}

/// A path inside the workspace is recorded relative, so it still works when pulled on another machine.
fn data_file(typed: &str, root: &Path) -> Result<String> {
    if typed.is_empty() {
        return Ok(String::new());
    }
    let full = std::path::absolute(typed)?;
    let Ok(real) = full.canonicalize() else {
        bail!("data file {typed} not found");
    };
    let root = root.canonicalize()?;
    let shown = real.strip_prefix(&root).unwrap_or(&real);
    Ok(shown.to_string_lossy().into_owned())
}

/// Applies the typed flags to the monitor. Returns the number of `-i` items when what runs changed.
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
        // One run takes data from one place only.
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
    // `false` stops overriding the app setting; it does not force it on.
    if let Some(insecure) = settings.insecure {
        doc.send.verify_tls = insecure.then_some(false);
    }
    if let Some(block) = settings.block_redirects {
        doc.send.follow_redirects = block.then_some(false);
    }
    Ok(changed.then_some(items.len()))
}
