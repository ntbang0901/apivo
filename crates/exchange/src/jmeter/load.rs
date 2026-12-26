//! Cấu hình tải của các Thread Group, cho phần đo hiệu năng.

use s1post_store::RunConfig;

use super::plan::{self, Node, flag, prop};
use crate::{Unreadable, xml};

/// App không gửi cùng lúc nhiều hơn số này, nên tên cách chạy phải nói đúng như vậy.
const MOST_TOGETHER: u32 = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThreadGroupKind {
    Main,
    Setup,
    Teardown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadPlan {
    pub name: String,
    pub kind: ThreadGroupKind,
    pub users: u32,
    /// Thời gian để tăng từ 0 tới đủ số người dùng.
    pub ramp_up_secs: u32,
    /// `None` là lặp tới khi hết thời lượng hoặc tới khi dừng tay.
    pub loops: Option<u32>,
    pub duration_secs: Option<u32>,
    pub delay_secs: u32,
}

/// Cấu hình của mọi Thread Group đang bật trong một file `.jmx`.
pub fn load_plans(bytes: &[u8]) -> Result<Vec<LoadPlan>, Unreadable> {
    let document = xml::parse(bytes)?;
    let top = plan::tree(&document.root)?;
    Ok(top
        .children
        .iter()
        .filter(|node| node.is_on())
        .filter_map(load_plan)
        .collect())
}

pub fn load_plan(group: &Node) -> Option<LoadPlan> {
    let kind = match group.kind() {
        "ThreadGroup" => ThreadGroupKind::Main,
        "SetupThreadGroup" => ThreadGroupKind::Setup,
        "PostThreadGroup" => ThreadGroupKind::Teardown,
        _ => return None,
    };
    let element = group.element;
    let number = |name: &str| parse(&prop(element, name));
    let controller = element
        .elements()
        .find(|one| one.value("name") == "ThreadGroup.main_controller");
    let loops = controller.and_then(|one| {
        let forever = flag(one, "LoopController.continue_forever");
        let count = prop(one, "LoopController.loops");
        // `-1` hay "tiếp tục mãi" là không giới hạn số vòng.
        (!forever && count.trim() != "-1").then(|| parse(&count).unwrap_or(1))
    });
    let scheduled = flag(element, "ThreadGroup.scheduler");
    Some(LoadPlan {
        name: group.name().to_owned(),
        kind,
        users: number("ThreadGroup.num_threads").unwrap_or(1),
        ramp_up_secs: number("ThreadGroup.ramp_time").unwrap_or(0),
        loops,
        duration_secs: number("ThreadGroup.duration").filter(|secs| scheduled && *secs > 0),
        delay_secs: number("ThreadGroup.delay")
            .filter(|_| scheduled)
            .unwrap_or(0),
    })
}

/// Số viết thẳng, hoặc giá trị mặc định trong `${__P(tên,10)}`.
fn parse(text: &str) -> Option<u32> {
    let text = text.trim();
    let default = text
        .strip_prefix("${__P(")
        .or_else(|| text.strip_prefix("${__property("))
        .and_then(|rest| rest.strip_suffix(")}"))
        .and_then(|inside| inside.rsplit(',').next());
    default.unwrap_or(text).trim().parse().ok()
}

impl LoadPlan {
    /// Cách chạy gần nhất mà app làm được: mỗi người dùng một luồng, đủ số vòng. Không có với nhóm
    /// chuẩn bị, dọn dẹp, và nhóm chỉ chạy một lần.
    pub fn suggested_run(&self) -> Option<RunConfig> {
        let users = self.users.max(1);
        let loops = self.loops.unwrap_or(1).max(1);
        if self.kind != ThreadGroupKind::Main || (users == 1 && loops == 1) {
            return None;
        }
        let together = users.min(MOST_TOGETHER);
        let limited = match together < users {
            true => format!(", cùng lúc {together}"),
            false => String::new(),
        };
        Some(RunConfig {
            name: format!(
                "Theo JMeter: {} ({users} người dùng × {loops} vòng{limited})",
                self.name
            ),
            iterations: Some(users.saturating_mul(loops)),
            threads: together,
            ..RunConfig::default()
        })
    }

    /// Một dòng cho người đọc.
    pub fn describe(&self) -> String {
        let mut parts = vec![format!("{} người dùng", self.users)];
        if self.ramp_up_secs > 0 {
            parts.push(format!("tăng dần trong {} giây", self.ramp_up_secs));
        }
        parts.push(match self.loops {
            Some(loops) => format!("mỗi người {loops} vòng"),
            None => "lặp tới khi dừng".into(),
        });
        if let Some(duration) = self.duration_secs {
            parts.push(format!("trong {duration} giây"));
        }
        if self.delay_secs > 0 {
            parts.push(format!("bắt đầu sau {} giây", self.delay_secs));
        }
        parts.join(", ")
    }
}
