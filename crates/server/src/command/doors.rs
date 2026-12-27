//! In mọi đường vào, lấy từ chính danh sách mà server dùng.

use std::path::Path;

use s1post_access::Act;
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
        Door::Session => "khóa bất kỳ, chỉ tới được phần mình có quyền".into(),
        Door::Key(act, target) => {
            let place = match target {
                Target::Server => "ở cả server",
                Target::Team => "ở team",
                Target::Workspace => "ở workspace",
                Target::Removed => "ở workspace đã xóa",
                Target::Inside => "trong workspace, hỏi theo từng phần tử",
                Target::Item => "ở phần tử",
            };
            format!("cần quyền {} {place}", name(act))
        }
    }
}

fn name(act: Act) -> &'static str {
    match act {
        Act::See => "thấy tên",
        Act::Read => "đọc",
        Act::Run => "chạy",
        Act::Comment => "bình luận",
        Act::Fork => "tách bản riêng",
        Act::Export => "xuất",
        Act::Edit => "sửa",
        Act::Create => "tạo",
        Act::Remove => "xóa",
        Act::Deploy => "triển khai",
        Act::Share => "chia sẻ",
        Act::Publish => "công bố",
        Act::Settings => "đổi cài đặt",
        Act::Members => "quản lý thành viên",
        Act::UseSecret => "dùng bí mật",
        Act::RevealSecret => "xem bí mật",
        Act::ManageSecret => "quản lý bí mật",
        Act::TeamMembers => "quản lý người",
        Act::TeamSettings => "đổi cài đặt",
        Act::Keys => "quản lý khóa API",
        Act::Audit => "xem nhật ký",
        Act::Billing => "xem chi phí",
        Act::Groups => "quản lý nhóm",
        Act::CreateWorkspace => "tạo workspace",
        Act::ApprovePublic => "duyệt thứ công khai",
        Act::Catalog => "quản lý danh mục",
        Act::Governance => "đặt quy định",
        Act::ServerSettings => "đổi cài đặt",
        Act::Backup => "sao lưu",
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
