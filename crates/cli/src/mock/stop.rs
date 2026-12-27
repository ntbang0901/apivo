//! `s1post mock stop` và `delete`.

use std::{
    env,
    path::PathBuf,
    time::{Duration, Instant},
};

use anyhow::{Result, bail};
use s1post_local::{TrashEntry, now};
use s1post_mock::{running, running::Running};
use s1post_store::{Workspace, new_id};
use serde_json::json;

use super::{
    manage::{Declined, open, report, running_of},
    say,
};
use crate::{
    args::{DeleteMockArgs, StopMockArgs},
    ask::{self, Answer},
    machine,
    serving::{known_space, real},
    vault,
};

/// Đợi tới khi mọi mock trong `found` rời sổ.
async fn gone(found: &[Running], within: Duration) -> Result<bool> {
    let data = machine::data_dir()?;
    let started = Instant::now();
    loop {
        let listed = running::listed(&data);
        if found.iter().all(|one| !listed.contains(one)) {
            return Ok(true);
        }
        if started.elapsed() >= within {
            return Ok(false);
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
        // Dọn dòng của chương trình đã chết mà không kịp xóa.
        running::all(&data).await;
    }
}

/// Kết thúc tiến trình `s1post mock run` không chịu tự dừng.
#[cfg(unix)]
async fn end_process(one: &Running) -> Result<bool> {
    use rustix::process::{Pid, Signal, kill_process};

    // Số tiến trình có thể đã được cấp cho chương trình khác.
    let is_same = one.started.is_some() && running::started_at(one.pid) == one.started;
    if !one.command || !is_same {
        return Ok(false);
    }
    let pid = i32::try_from(one.pid).ok().and_then(Pid::from_raw);
    let Some(pid) = pid else { return Ok(false) };
    for signal in [Signal::TERM, Signal::KILL] {
        kill_process(pid, signal).ok();
        for _ in 0..20 {
            if running::started_at(one.pid) != one.started {
                return Ok(true);
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
    Ok(false)
}

#[cfg(not(unix))]
async fn end_process(_: &Running) -> Result<bool> {
    Ok(false)
}

/// `true` khi phải kết thúc tiến trình.
async fn stop_all(found: &[Running], within: Duration) -> Result<bool> {
    for one in found {
        running::ask_to_stop(one).await;
    }
    if gone(found, within).await? {
        return Ok(false);
    }
    let data = machine::data_dir()?;
    let listed = running::listed(&data);
    for one in found.iter().filter(|one| listed.contains(one)) {
        if !one.command {
            bail!("mock đang chạy trong app mà không chịu dừng, hãy dừng nó ở app");
        }
        if !end_process(one).await? {
            bail!("không dừng được tiến trình {} đang chạy mock", one.pid);
        }
        let _ = std::fs::remove_file(data.join("running").join(format!("{}.json", one.port)));
    }
    Ok(true)
}

pub async fn stop(args: StopMockArgs) -> Result<u8> {
    let done = async {
        let (space, id) = open(&args.mock)?;
        let data = machine::data_dir()?;
        running::all(&data).await;
        // Cả mock đang treo, chưa kịp trả lời, cũng phải dừng được.
        let found: Vec<Running> = running::listed(&data)
            .into_iter()
            .filter(|one| one.mock == id && real(&one.workspace) == real(space.root()))
            .collect();
        let within = Duration::from_secs(args.timeout.into());
        let forced = !found.is_empty() && stop_all(&found, within).await?;
        let first = found.first();
        if args.json {
            say(&json!({
                "wasRunning": first.is_some(),
                "forced": forced,
                "pid": first.map(|one| one.pid),
                "port": first.map(|one| one.port),
            })
            .to_string());
            return Ok(());
        }
        let name = space.get(&id)?.doc.name().to_owned();
        match first {
            None => say(&format!("Mock «{name}» không chạy")),
            Some(one) if forced => say(&format!(
                "Mock «{name}» không tự dừng nên đã kết thúc tiến trình {}",
                one.pid
            )),
            Some(one) => say(&format!("Đã dừng mock «{name}» ở cổng {}", one.port)),
        }
        Ok(())
    };
    report(args.json, done.await)
}

/// Chuyển mock vào thùng rác của app. `false` khi app chưa từng mở workspace này.
fn throw_away(space: &mut Workspace, id: &str) -> Result<bool> {
    let Some(db) = vault::open()? else {
        return Ok(false);
    };
    let manifest = space.manifest().id.clone();
    let Some(known) = known_space(&db, space.root(), &manifest) else {
        return Ok(false);
    };
    let folder: PathBuf = machine::data_dir()?.join("trash").join(&known.id);
    let removed = space.remove(id, &folder)?;
    // Cùng dạng với những gì app ghi, để app đưa về được.
    let origin = json!({
        "item": removed.id,
        "kind": removed.kind,
        "parent": removed.place.parent,
        "index": removed.place.index,
        "path": removed.path,
        "workspaceName": space.manifest().name,
        "workspacePath": space.root(),
    });
    db.add_trash(&TrashEntry {
        id: new_id(),
        workspace: known.id,
        removed_at: now(),
        kind: "mock".into(),
        name: removed.name,
        origin,
    })?;
    Ok(true)
}

async fn confirmed(name: &str) -> Result<()> {
    let prompt = format!("Xóa hẳn mock «{name}»? Gõ y rồi Enter để xóa: ");
    match ask::line(&prompt).await {
        Answer::Typed(typed) if typed.trim().eq_ignore_ascii_case("y") => Ok(()),
        Answer::Nobody => Err(Declined(
            "app chưa mở workspace này nên không có thùng rác, xóa là mất hẳn. Thêm --yes nếu chắc"
                .into(),
        )
        .into()),
        _ => Err(Declined("đã giữ lại mock".into()).into()),
    }
}

pub async fn delete(args: DeleteMockArgs) -> Result<u8> {
    let done = async {
        let (mut space, id) = open(&args.mock)?;
        let name = space.get(&id)?.doc.name().to_owned();
        let running = running_of(space.root(), &id).await?;
        stop_all(&running, Duration::from_secs(5)).await?;
        let trashed = throw_away(&mut space, &id)?;
        if !trashed {
            if !args.yes {
                confirmed(&name).await?;
            }
            let scratch = env::temp_dir().join(format!("s1post-xoa-{}", running::new_token()));
            space.remove(&id, &scratch)?;
            let _ = std::fs::remove_dir_all(scratch);
        }
        if args.json {
            say(&json!({ "name": name, "trashed": trashed }).to_string());
        } else if trashed {
            say(&format!("Đã chuyển mock «{name}» vào thùng rác của app"));
        } else {
            say(&format!("Đã xóa mock «{name}»"));
        }
        Ok(())
    };
    report(args.json, done.await)
}
