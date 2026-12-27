//! Chạy ngay một lượt.

use std::{
    env,
    process::{Command, Stdio},
    time::Duration,
};

use anyhow::{Context, Result, bail};
use s1post_store::Workspace;
use serde_json::{Value, json};

use super::{
    args::RunNowArgs,
    session::{Session, failed, id_of, name_of, unlock},
    show::{self, line},
};
use crate::{output::print, text::clean};

/// Lượt này được gọi từ nhánh và commit nào, khi chạy trong CI của GitHub hay GitLab.
fn origin() -> String {
    let set = |name: &str| env::var(name).ok().filter(|value| !value.is_empty());
    let branch = set("GITHUB_REF_NAME").or_else(|| set("CI_COMMIT_REF_NAME"));
    let commit = set("GITHUB_SHA").or_else(|| set("CI_COMMIT_SHA"));
    let branch = branch.map(|branch| format!("nhánh {branch}"));
    let commit =
        commit.map(|commit| format!("commit {}", commit.chars().take(8).collect::<String>()));
    let known: Vec<String> = branch.into_iter().chain(commit).collect();
    known.join(", ")
}

fn millis(limit: Duration) -> u32 {
    u32::try_from(limit.as_millis()).unwrap_or(u32::MAX)
}

/// Chạy và đợi. Monitor chưa bật vẫn chạy được.
pub async fn once(session: &Session, monitor: &str, limit: Option<Duration>) -> Result<Value> {
    unlock(&session.app).await?;
    let done = session
        .app
        .run_monitor(&session.workspace, monitor, origin(), limit.map(millis))
        .await
        .map_err(failed)?;
    Ok(serde_json::to_value(done)?)
}

pub fn code(point: &Value) -> u8 {
    u8::from(point["outcome"] != "passed")
}

/// Kết quả một lượt, kèm những request hỏng.
pub fn report(files: &Workspace, point: &Value) -> Result<()> {
    let number = |key: &str| point[key].as_u64().unwrap_or_default();
    let mut head = format!("Kết quả: {}. ", show::outcome(&point["outcome"]));
    if number("requests") == 0 {
        head.push_str("Chưa gửi request nào.");
    } else {
        head += &format!("{} request", number("requests"));
        if number("bad") > 0 {
            head += &format!(" ({} hỏng)", number("bad"));
        }
        if number("tests") > 0 {
            head += &format!(", {} test", number("tests"));
        }
        if number("testsFailed") > 0 {
            head += &format!(" ({} hỏng)", number("testsFailed"));
        }
        head += &format!(", {}", show::millis(&point["elapsed"]));
    }
    line(&head)?;
    let mut rows = vec![];
    for item in point["items"].as_array().into_iter().flatten() {
        if item[3] == "passed" {
            continue;
        }
        let entry = item[0].as_str().and_then(|id| files.get(id).ok());
        let name = entry.map_or_else(
            || show::text(&item[0]),
            |entry| clean(entry.doc.name()).into_owned(),
        );
        let status = item[1].as_u64();
        let status = status.map_or_else(|| "-".into(), |status| status.to_string());
        rows.push(vec![
            format!("  {name}"),
            status,
            show::millis(&item[2]),
            show::outcome(&item[3]).to_owned(),
        ]);
    }
    if !rows.is_empty() {
        print(show::table(&rows).as_bytes())?;
    }
    let note = show::text(&point["note"]);
    if !note.is_empty() {
        line(&note)?;
    }
    Ok(())
}

/// Tách một tiến trình chạy tiếp sau khi lệnh này đã thoát.
fn detach(session: &Session, monitor: &str, limit: Option<Duration>) -> Result<()> {
    let program = env::current_exe().context("không biết s1post đang nằm ở đâu")?;
    let mut command = Command::new(program);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt as _;
        // Chương trình kèm trong app chỉ là lệnh `s1post` khi được gọi bằng tên đó. Nhóm riêng để
        // Ctrl-C ở terminal không dừng lượt chạy.
        command.arg0("s1post").process_group(0);
    }
    command
        .args(["monitor", "run", monitor, "-x", "--workspace"])
        .arg(&session.root);
    if let Some(limit) = limit {
        command
            .arg("--timeout")
            .arg(format!("{}ms", limit.as_millis()));
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .context("không chạy được tiến trình nền")?;
    Ok(())
}

pub async fn run(session: &Session, args: &RunNowArgs) -> Result<u8> {
    let monitor = session.monitor(&args.one.monitor, false).await?;
    if args.detached {
        // Lỗi của tiến trình tách ra không ai thấy, nên những gì biết được thì nói trước.
        if monitor["running"] == true {
            bail!("monitor này đang chạy");
        }
        unlock(&session.app).await?;
        detach(session, id_of(&monitor), args.timeout)?;
        match args.one.json {
            true => show::json(&json!({ "id": id_of(&monitor), "started": true }))?,
            false => line(&format!(
                "Đã bắt đầu chạy \"{}\". Xem kết quả bằng: s1post monitor runs {}",
                name_of(&monitor),
                id_of(&monitor)
            ))?,
        }
        return Ok(0);
    }
    let point = once(session, id_of(&monitor), args.timeout).await?;
    match args.one.json {
        true => show::json(&point)?,
        false => report(&session.files()?, &point)?,
    }
    Ok(if args.suppress_exit_code {
        0
    } else {
        code(&point)
    })
}
