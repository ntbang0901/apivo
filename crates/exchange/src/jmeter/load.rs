//! Cấu hình tải của các Thread Group, cho phần đo hiệu năng.

use std::collections::HashMap;

use s1post_store::RunConfig;

use super::plan::{self, Node, flag, items, prop};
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
    /// Chữ viết trong file khi không đọc ra được số người dùng, ví dụ `${users}`.
    pub users_text: Option<String>,
    /// Thời gian để tăng từ 0 tới đủ số người dùng.
    pub ramp_up_secs: u32,
    /// `None` là lặp tới khi hết thời lượng hoặc tới khi dừng tay.
    pub loops: Option<u32>,
    /// Như `users_text`, cho số vòng.
    pub loops_text: Option<String>,
    pub duration_secs: Option<u32>,
    pub delay_secs: u32,
}

/// Cấu hình của mọi Thread Group đang bật trong một file `.jmx`.
pub fn load_plans(bytes: &[u8]) -> Result<Vec<LoadPlan>, Unreadable> {
    let document = xml::parse(bytes)?;
    let top = plan::tree(&document.root)?;
    let values = Values::of(&top);
    Ok(top
        .children
        .iter()
        .filter(|node| node.is_on())
        .filter_map(|group| load_plan(group, &values))
        .collect())
}

/// Biến khai ở Test Plan, nơi số người dùng và số vòng hay được đặt.
#[derive(Default)]
pub struct Values(HashMap<String, String>);

impl Values {
    pub fn of(plan: &Node) -> Self {
        let own = items(
            plan.element,
            "TestPlan.user_defined_variables",
            "Arguments.arguments",
        );
        let beside = plan
            .children
            .iter()
            .filter(|node| node.is_on() && node.kind() == "Arguments")
            .flat_map(|node| items(node.element, "", "Arguments.arguments"));
        let pairs = own
            .into_iter()
            .chain(beside)
            .map(|one| (prop(one, "Argument.name"), prop(one, "Argument.value")));
        Self(pairs.collect())
    }

    /// Số viết thẳng, giá trị mặc định trong `${__P(tên,10)}`, hoặc giá trị của biến.
    fn number(&self, text: &str) -> Option<i64> {
        let mut text = text.trim();
        // Biến có thể trỏ sang biến khác, nhưng không quá vài lần.
        for _ in 0..8 {
            if let Ok(number) = text.parse() {
                return Some(number);
            }
            let inside = text.strip_prefix("${")?.strip_suffix('}')?;
            let function = ["__P(", "__property("]
                .iter()
                .find_map(|name| inside.strip_prefix(name));
            text = match function {
                Some(arguments) => arguments.strip_suffix(')')?.rsplit(',').next()?,
                None => self.0.get(inside)?,
            }
            .trim();
        }
        None
    }
}

pub fn load_plan(group: &Node, values: &Values) -> Option<LoadPlan> {
    let kind = match group.kind() {
        "ThreadGroup" => ThreadGroupKind::Main,
        "SetupThreadGroup" => ThreadGroupKind::Setup,
        "PostThreadGroup" => ThreadGroupKind::Teardown,
        _ => return None,
    };
    let element = group.element;
    let read = |text: &str| values.number(text).and_then(|one| u32::try_from(one).ok());
    let number = |name: &str| read(&prop(element, name));
    let unread = |text: &str| {
        let text = text.trim();
        (!text.is_empty() && values.number(text).is_none()).then(|| text.to_owned())
    };
    let users = prop(element, "ThreadGroup.num_threads");
    let controller = element
        .elements()
        .find(|one| one.value("name") == "ThreadGroup.main_controller");
    let count = controller
        .map(|one| prop(one, "LoopController.loops"))
        .unwrap_or_default();
    let loops = controller.and_then(|one| {
        let forever = flag(one, "LoopController.continue_forever");
        // `-1` hay "tiếp tục mãi" là không giới hạn số vòng.
        (!forever && values.number(&count) != Some(-1)).then(|| read(&count).unwrap_or(1))
    });
    let scheduled = flag(element, "ThreadGroup.scheduler");
    Some(LoadPlan {
        name: group.name().to_owned(),
        kind,
        users: read(&users).unwrap_or(1),
        users_text: unread(&users),
        ramp_up_secs: number("ThreadGroup.ramp_time").unwrap_or(0),
        loops_text: loops.and_then(|_| unread(&count)),
        loops,
        duration_secs: number("ThreadGroup.duration").filter(|secs| scheduled && *secs > 0),
        delay_secs: number("ThreadGroup.delay")
            .filter(|_| scheduled)
            .unwrap_or(0),
    })
}

impl LoadPlan {
    /// Cách chạy gần nhất mà app làm được: mỗi người dùng một luồng, đủ số vòng. Không có với nhóm
    /// chuẩn bị, dọn dẹp, nhóm chỉ chạy một lần, và nhóm chưa biết số người dùng hay số vòng.
    pub fn suggested_run(&self) -> Option<RunConfig> {
        let users = self.users.max(1);
        let loops = self.loops.unwrap_or(1).max(1);
        let is_known = self.users_text.is_none() && self.loops_text.is_none();
        if self.kind != ThreadGroupKind::Main || (users == 1 && loops == 1) || !is_known {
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

    /// Khác với chạy mỗi request một lần.
    pub fn is_special(&self) -> bool {
        let is_known = self.users_text.is_none() && self.loops_text.is_none();
        let is_once = self.users == 1 && self.loops == Some(1);
        !(is_known && is_once) || self.duration_secs.is_some() || self.delay_secs > 0
    }

    /// Một dòng cho người đọc.
    pub fn describe(&self) -> String {
        let mut parts = vec![match &self.users_text {
            Some(text) => format!("số người dùng là {text}"),
            None => format!("{} người dùng", self.users),
        }];
        if self.ramp_up_secs > 0 {
            parts.push(format!("tăng dần trong {} giây", self.ramp_up_secs));
        }
        parts.push(match (&self.loops_text, self.loops) {
            (Some(text), _) => format!("mỗi người {text} vòng"),
            (None, Some(loops)) => format!("mỗi người {loops} vòng"),
            (None, None) => "lặp tới khi dừng".into(),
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
