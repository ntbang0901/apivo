//! What a Thread Group or controller leaves behind: load settings, notes and a suggested run.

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
                    "Loop Controller with loop count {}: the app cannot repeat a single folder yet",
                    loops.trim()
                )
            }
            "IfController" => format!(
                "the If Controller condition could not be converted, requests in the folder always run: {}",
                prop(element, "IfController.condition").trim()
            ),
            "WhileController" => format!(
                "the While Controller condition could not be converted, requests in the folder run once: {}",
                prop(element, "WhileController.condition").trim()
            ),
            "ForeachController" => {
                "ForEach Controller could not be converted, requests in the folder run once".into()
            }
            "OnceOnlyController" => {
                "Once Only Controller: the app runs this folder in every iteration".into()
            }
            "RandomController"
            | "RandomOrderController"
            | "ThroughputController"
            | "InterleaveControl"
            | "SwitchController"
            | "CriticalSectionController" => format!(
                "{} picks or reorders requests; the app runs every request in turn",
                node.kind()
            ),
            "ModuleController" | "IncludeController" => format!(
                "{} calls a part of the test elsewhere, which could not be converted",
                node.kind()
            ),
            "TestFragmentController" => {
                "Test Fragment: JMeter only runs it when called, while the app runs it as a folder"
                    .into()
            }
            _ => return,
        };
        self.note_here(text);
    }

    /// Folder description: notes and load settings.
    pub(super) fn about(&mut self, node: &Node) -> String {
        let mut parts = vec![prop(node.element, "TestPlan.comments").trim().to_owned()];
        // One user running one iteration is exactly what the app does, so there is nothing to say.
        if let Some(plan) = load_plan(node, &self.values).filter(LoadPlan::is_special) {
            let text = format!("Load settings in JMeter: {}.", plan.describe());
            let how = match plan.suggested_run() {
                Some(run) => format!(
                    "choose \"{}\" under \"Saved configurations\" to run all iterations; the ramp-up time cannot be converted",
                    run.name
                ),
                None => "set the iteration count when running the collection".into(),
            };
            self.note_here(format!("{text} The app does not run load tests yet, {how}"));
            parts.push(text);
        }
        parts.retain(|part| !part.is_empty());
        parts.join("\n\n")
    }

    /// The run matching a Thread Group's load settings.
    pub(super) fn suggest_run(&mut self, plan: &Node, group: &Node, id: &str) {
        let Some(mut run) = load_plan(group, &self.values).and_then(|load| load.suggested_run())
        else {
            return;
        };
        run.items = vec![id.to_owned()];
        // A timer set on the Test Plan or on a group applies to every request of the group.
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
