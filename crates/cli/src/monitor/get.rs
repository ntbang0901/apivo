//! `monitor get`: cấu hình, lượt cuối, lượt tới và điều cần sửa.

use anyhow::Result;
use serde_json::{Value, json};

use super::{
    args::OneArgs,
    scripts,
    session::{Session, id_of, name_of},
    show::{self, Time, line, table},
};
use crate::{output::print, text::clean};

pub async fn get(session: &Session, args: &OneArgs, time: Time) -> Result<u8> {
    let monitor = session.monitor(&args.monitor, true).await?;
    if !monitor["removedAt"].is_null() {
        match args.json {
            true => show::json(&json!({ "monitor": monitor }))?,
            false => line(&format!(
                "\"{}\" đã xóa lúc {}. Lấy lại bằng: s1post monitor restore {}",
                name_of(&monitor),
                time.of(&monitor["removedAt"]),
                id_of(&monitor)
            ))?,
        }
        return Ok(0);
    }
    let id = json!({ "id": id_of(&monitor) });
    let file = session.call("monitor.read", id.clone()).await?;
    let problems = session.call("monitor.check", id.clone()).await?;
    let changes = session.call("monitor.changes", id).await?;
    if args.json {
        show::json(&json!({
            "monitor": monitor,
            "doc": file["doc"],
            "vaultCopies": file["vaultCopies"],
            "problems": problems,
            "changes": changes,
        }))?;
        return Ok(0);
    }
    let files = session.files()?;
    let named = |id: &Value| {
        let entry = id.as_str().and_then(|id| files.get(id).ok());
        entry.map_or_else(
            || "(không còn nữa)".into(),
            |entry| clean(entry.doc.name()).into_owned(),
        )
    };
    let targets = monitor["targets"].as_array().into_iter().flatten();
    let targets: Vec<String> = targets.map(&named).collect();
    let environment = match monitor["environment"].is_null() {
        true => "không dùng".into(),
        false => named(&monitor["environment"]),
    };
    let mut rows = vec![
        ("Tên", name_of(&monitor)),
        ("ID", id_of(&monitor).to_owned()),
        ("File", show::text(&monitor["path"])),
        ("Chạy", targets.join(", ")),
        ("Environment", environment),
        ("Lịch", show::schedule(&monitor["schedule"])),
        ("Trên máy này", show::state(&monitor).to_owned()),
        ("Sức khỏe", show::health(&monitor["health"]).to_owned()),
    ];
    if monitor["last"].is_object() {
        let last = &monitor["last"];
        let what = format!(
            "{}, {}",
            time.of(&last["at"]),
            show::outcome(&last["outcome"])
        );
        rows.push(("Lượt cuối", what));
    }
    if !monitor["nextAt"].is_null() {
        rows.push(("Lượt tới", time.of(&monitor["nextAt"])));
    }
    if monitor["running"] == true {
        rows.push(("Đang chạy", "có".into()));
    }
    let rows: Vec<Vec<String>> = rows
        .into_iter()
        .map(|(key, value)| vec![format!("{key}:"), value])
        .collect();
    print(table(&rows).as_bytes())?;

    let mut wrong: Vec<String> = vec![];
    if !monitor["problem"].is_null() {
        wrong.push(show::text(&monitor["problem"]));
    }
    let found = problems.as_array().cloned().unwrap_or_default();
    wrong.extend(found.iter().map(|problem| show::text(&problem["text"])));
    if !wrong.is_empty() {
        line("Cần xem:")?;
        for text in wrong {
            line(&format!("  - {text}"))?;
        }
    }
    let locked = problems_of(&found, "vaultLocked");
    if !locked.is_empty() {
        let keep: Vec<String> = locked
            .iter()
            .map(|one| format!("--keep \"{one}\""))
            .collect();
        line(&format!(
            "Giữ bản cho monitor: s1post monitor vault \"{}\" {}",
            name_of(&monitor),
            keep.join(" ")
        ))?;
    }
    let is_script = |problem: &Value| problem["kind"] == "script";
    if found.iter().any(is_script)
        && scripts::of(session, id_of(&monitor))
            .await?
            .iter()
            .any(scripts::is_waiting)
    {
        line(&format!(
            "Xem và cho phép script: s1post monitor vault \"{}\" --allow-scripts",
            name_of(&monitor)
        ))?;
    }
    let listed = |key: &str| {
        let requests = changes[key].as_array().into_iter().flatten();
        let names: Vec<String> = requests
            .map(|request| match show::text(&request["name"]) {
                name if name.is_empty() => show::text(&request["id"]),
                name => name,
            })
            .collect();
        names.join(", ")
    };
    for (key, said) in [
        ("added", "Request mới, monitor chưa chạy"),
        ("removed", "Request đã xóa"),
    ] {
        let names = listed(key);
        if !names.is_empty() {
            line(&format!("{said}: {names}"))?;
        }
    }
    Ok(0)
}

/// Tên nêu trong những điều thuộc loại này.
fn problems_of(found: &[Value], kind: &str) -> Vec<String> {
    let of_kind = found.iter().filter(|problem| problem["kind"] == kind);
    of_kind
        .flat_map(|problem| problem["names"].as_array().into_iter().flatten())
        .map(show::text)
        .collect()
}
