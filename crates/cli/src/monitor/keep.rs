//! Giữ giờ: ở tiền cảnh, nhờ hệ điều hành, hay đúng một lượt.

use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
};

use anyhow::Result;
use s1post_local::{DbError, now};
use s1post_service::{App, AppEvent, Envelope};
use serde_json::{Value, json};

use super::{
    args::{BackgroundCommand, TickArgs, WatchArgs},
    session::{self, failed, id_of, name_of},
    show::{self, Time, line},
};
use crate::interrupt::Interrupts;

/// Chỉ những workspace được nói tới, cho tới khi bị dừng.
pub async fn watch(given: &[PathBuf], args: &WatchArgs, time: Time) -> Result<u8> {
    let roots = match given.is_empty() {
        true => vec![session::workspace_root(None)?],
        false => given
            .iter()
            .map(|root| session::workspace_root(Some(root)))
            .collect::<Result<_>>()?,
    };
    let app = session::app()?;
    let mut watched = HashSet::new();
    let mut also = vec![];
    let mut names = HashMap::new();
    let mut scheduled = 0;
    for root in roots {
        let workspace = app
            .attach(&std::path::absolute(root)?)
            .await
            .map_err(failed)?;
        for monitor in &note_names(&app, &workspace, &mut names).await? {
            let cron = monitor["schedule"]["cron"].as_str().unwrap_or_default();
            if cron.is_empty() || !monitor["removedAt"].is_null() {
                continue;
            }
            if monitor["enabled"] == true {
                scheduled += 1;
            } else if args.all {
                scheduled += 1;
                also.push((workspace.clone(), id_of(monitor).to_owned()));
            }
        }
        watched.insert(workspace);
    }
    session::unlock(&app).await?;
    let mut events = app.events();
    let mut stop = Interrupts::listen()?;
    app.watch_only(Some(watched.clone()), also);
    if !app.own_clock().map_err(failed)? {
        line(
            "App hay một tiến trình khác đang giữ lịch. Lệnh này đợi, khi nơi đó tắt thì chạy tiếp.",
        )?;
    }
    app.keep_time();
    match scheduled {
        0 => line("Chưa monitor nào bật. Thêm --all để chạy cả monitor chưa bật trên máy này.")?,
        count => line(&format!(
            "Đang giữ lịch cho {count} monitor. Bấm Ctrl-C để thôi."
        ))?,
    }
    loop {
        let event = tokio::select! {
            interrupt = stop.next() => return Ok(interrupt.code()),
            event = events.next() => event,
        };
        match event {
            Some(Envelope {
                workspace: Some(workspace),
                event: AppEvent::MonitorRan { monitor, point },
            }) if watched.contains(&workspace) => {
                let point = serde_json::to_value(point)?;
                // Monitor tạo sau khi lệnh này chạy thì chưa có tên trong sổ.
                if !names.contains_key(&monitor) {
                    note_names(&app, &workspace, &mut names).await?;
                }
                let name = names.get(&monitor).cloned().unwrap_or(monitor);
                let note = show::text(&point["note"]);
                let note = match note.is_empty() {
                    true => note,
                    false => format!(". {note}"),
                };
                line(&format!(
                    "{} {name}: {}{note}",
                    time.of(&point["at"]),
                    show::outcome(&point["outcome"])
                ))?;
            }
            Some(_) => {}
            None => return Ok(0),
        }
    }
}

/// Ghi tên mọi monitor của workspace vào `names` và trả về chúng.
async fn note_names(
    app: &App,
    workspace: &str,
    names: &mut HashMap<String, String>,
) -> Result<Vec<Value>> {
    // `monitor.list` chỉ thấy những file đã đọc, nên đọc lại trước.
    app.call(Some(workspace), "workspace.reload", json!({}))
        .await
        .map_err(failed)?;
    let all = app.call(Some(workspace), "monitor.list", json!({})).await;
    let all = all.map_err(failed)?.as_array().cloned().unwrap_or_default();
    names.extend(
        all.iter()
            .map(|monitor| (id_of(monitor).to_owned(), name_of(monitor))),
    );
    Ok(all)
}

pub async fn background(command: &BackgroundCommand) -> Result<u8> {
    let (method, args) = match command {
        BackgroundCommand::On(args) => ("background.on", args),
        BackgroundCommand::Off(args) => ("background.off", args),
        BackgroundCommand::Status(args) => ("background.status", args),
    };
    let app = session::app()?;
    let status = app.call(None, method, json!({})).await.map_err(failed)?;
    if args.json {
        show::json(&status)?;
    } else {
        describe(&status)?;
    }
    // Cron chỉ gọi vào đầu phút sau, nên chưa thấy gọi chưa phải là hỏng.
    let silent = method == "background.on" && status["running"] != true;
    Ok(u8::from(silent && status["file"] != "crontab"))
}

fn describe(status: &Value) -> Result<()> {
    line(
        match (&status["supported"], &status["on"], &status["running"]) {
            (Value::Bool(false), ..) => "Máy này không chạy nền được.",
            (_, Value::Bool(true), Value::Bool(true)) => {
                "Chạy nền đang bật, hệ điều hành đã gọi trong vài phút gần đây."
            }
            (_, Value::Bool(true), _) => "Đã cài chạy nền nhưng hệ điều hành chưa gọi.",
            _ => "Chạy nền đang tắt.",
        },
    )?;
    if status["on"] == true {
        line("Máy phải đang thức thì lịch mới chạy.")?;
    }
    let file = show::text(&status["file"]);
    if !file.is_empty() {
        line(&format!("File đã cài: {file}"))?;
    }
    let note = show::text(&status["note"]);
    if !note.is_empty() {
        line(&note)?;
    }
    Ok(())
}

pub async fn tick(args: &TickArgs) -> Result<u8> {
    let app = match App::start_beside(session::options()?) {
        Ok(app) => app,
        // App bản mới đã nâng dữ liệu; lịch là việc của bản đó, không phải lỗi cần kêu mỗi phút.
        Err(error) if error.message == DbError::Newer.to_string() => return Ok(0),
        Err(error) => return Err(failed(error)),
    };
    app.tick(args.at.unwrap_or_else(now))
        .await
        .map_err(failed)?;
    Ok(0)
}
