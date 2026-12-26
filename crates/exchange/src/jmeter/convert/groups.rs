//! Những gì một Thread Group hay controller để lại: cấu hình tải, lời chú và cách chạy gợi ý.

use super::Converter;
use crate::jmeter::{
    load::{LoadPlan, load_plan},
    plan::{Node, prop},
};

impl Converter<'_> {
    pub(super) fn controller_note(&mut self, node: &Node) {
        let element = node.element;
        let text = match node.kind() {
            "LoopController" => {
                let loops = prop(element, "LoopController.loops");
                if loops.trim() == "1" {
                    return;
                }
                format!(
                    "Loop Controller lặp {} lần: app chưa lặp riêng một folder",
                    loops.trim()
                )
            }
            "IfController" => format!(
                "điều kiện của If Controller chưa chuyển được, request trong folder luôn chạy: {}",
                prop(element, "IfController.condition").trim()
            ),
            "WhileController" => format!(
                "điều kiện của While Controller chưa chuyển được, request trong folder chạy một lần: {}",
                prop(element, "WhileController.condition").trim()
            ),
            "ForeachController" => {
                "ForEach Controller chưa chuyển được, request trong folder chạy một lần".into()
            }
            "OnceOnlyController" => "Once Only Controller: app chạy folder này ở mọi vòng".into(),
            "RandomController"
            | "RandomOrderController"
            | "ThroughputController"
            | "InterleaveControl"
            | "SwitchController"
            | "CriticalSectionController" => format!(
                "{} chọn hoặc đổi thứ tự request; app chạy lần lượt mọi request",
                node.kind()
            ),
            "ModuleController" | "IncludeController" => format!(
                "{} gọi phần test ở chỗ khác, app chưa chuyển được",
                node.kind()
            ),
            "TestFragmentController" => {
                "Test Fragment: JMeter chỉ chạy nó khi được gọi tới, còn app chạy như một folder"
                    .into()
            }
            _ => return,
        };
        self.note_here(text);
    }

    /// Mô tả folder: lời chú và cấu hình tải.
    pub(super) fn about(&mut self, node: &Node) -> String {
        let mut parts = vec![prop(node.element, "TestPlan.comments").trim().to_owned()];
        // Một người dùng chạy một vòng thì app chạy đúng như vậy, không có gì phải nói.
        if let Some(plan) = load_plan(node, &self.values).filter(LoadPlan::is_special) {
            let text = format!("Cấu hình tải trong JMeter: {}.", plan.describe());
            let how = match plan.suggested_run() {
                Some(run) => format!(
                    "chọn \"{}\" trong \"Cách chạy đã lưu\" để chạy đủ số vòng; thời gian tăng dần không chuyển được",
                    run.name
                ),
                None => "khi chạy collection thì đặt số vòng ở phần chạy".into(),
            };
            self.note_here(format!("{text} App chưa chạy đo tải, {how}"));
            parts.push(text);
        }
        parts.retain(|part| !part.is_empty());
        parts.join("\n\n")
    }

    /// Cách chạy theo cấu hình tải của một Thread Group.
    pub(super) fn suggest_run(&mut self, plan: &Node, group: &Node, id: &str) {
        let Some(mut run) = load_plan(group, &self.values).and_then(|load| load.suggested_run())
        else {
            return;
        };
        run.items = vec![id.to_owned()];
        // Timer đặt thẳng ở Test Plan hay ở nhóm áp cho mọi request của nhóm.
        run.delay_ms = [plan, group]
            .iter()
            .flat_map(|level| &level.children)
            .filter(|node| node.is_on() && node.kind() == "ConstantTimer")
            .filter_map(|node| {
                let delay = prop(node.element, "ConstantTimer.delay");
                delay.trim().parse::<u32>().ok()
            })
            .fold(0, u32::saturating_add);
        self.runs.push(run);
    }
}
