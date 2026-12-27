//! In mọi đường vào, lấy từ chính danh sách mà server dùng.

use std::path::Path;

use serde_json::{Value, json};

use crate::{
    config::{Config, TlsMode},
    door::{Door, Endpoint, Target, error::Trouble},
    invite::Invite,
};

pub fn doors(data: &Path, as_json: bool) -> Result<String, Trouble> {
    let config = match data.join(crate::config::FILE).exists() {
        true => Config::load(data)?,
        false => Config::default(),
    };
    let protocol = match config.tls {
        TlsMode::Proxy => "HTTP sau proxy",
        _ => "HTTPS",
    };
    let endpoints = crate::endpoints();
    if as_json {
        let list: Vec<Value> = endpoints.iter().map(described).collect();
        let all = json!({
            "listen": config.listen.to_string(),
            "protocol": protocol,
            "doors": list,
        });
        return Ok(serde_json::to_string_pretty(&all)?);
    }
    let mut text = format!("Nghe ở {} bằng {protocol}.\n", config.listen);
    // Chưa chuẩn bị thì chưa có chứng chỉ để mời ai.
    if super::is_set_up(data)? {
        let invite = Invite::of(data, &config)?;
        if let Some(pin) = &invite.fingerprint {
            text += &format!("Vân tay chứng chỉ: {pin}\n");
        }
        text += &format!("Link mời: {}\n", invite.link);
    }
    text.push('\n');
    for endpoint in &endpoints {
        text += &format!(
            "{:<7}{:<52}{}\n",
            endpoint.method.as_str(),
            endpoint.path,
            lock(endpoint.door)
        );
    }
    Ok(text.trim_end().to_owned())
}

fn lock(door: Door) -> String {
    match door {
        Door::Open(why) => format!("không khóa: {why}"),
        Door::Session => "khóa bất kỳ, chỉ đụng thứ của mình".into(),
        Door::Key(act, target) => {
            let place = match target {
                Target::Server => "cả server",
                Target::Team => "team",
                Target::Workspace => "workspace",
                Target::Removed => "workspace đã xóa",
                Target::Inside => "trong workspace, lọc theo từng phần tử",
                Target::Item => "phần tử",
            };
            format!("cần quyền {act:?} trên {place}")
        }
    }
}

fn described(endpoint: &Endpoint) -> Value {
    let open = match endpoint.door {
        Door::Open(why) => Some(why),
        _ => None,
    };
    json!({
        "method": endpoint.method.as_str(),
        "path": endpoint.path,
        "lock": lock(endpoint.door),
        "openBecause": open,
        "says": endpoint.says,
    })
}
