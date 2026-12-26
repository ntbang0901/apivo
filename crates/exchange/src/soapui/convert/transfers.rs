//! Property Transfer thành script đặt biến, hay chỗ điền biến trong request đích.

use super::{Converter, steps::Case};
use crate::{
    legacy::variables::clean,
    soapui::{
        expand::{Owner, Scope},
        transfer::{self, Transfer},
    },
};

impl Converter<'_> {
    pub(super) fn transfer(
        &mut self,
        one: &Transfer,
        position: usize,
        case: &mut Case,
        scope: &Scope,
    ) {
        let Some((suite, number)) = scope.case else {
            return;
        };
        let owner = |step: &str| {
            let called = || {
                let found = scope.calls.iter().find(|(name, ..)| name == step);
                found.map(|&(_, suite, number)| Owner::Case(suite, number))
            };
            let own = transfer::level(step, suite, number).or_else(|| {
                scope
                    .properties
                    .iter()
                    .any(|name| name == step)
                    .then(|| Owner::Step(suite, number, step.to_owned()))
            });
            own.or_else(called)
        };
        let failed = |why: &str| format!("property transfer \"{}\" {why}", one.title());
        let target = if one.target_type.eq_ignore_ascii_case("request") {
            let variable = clean(&format!("{}_{}", one.target_step, one.name)).replace(' ', "_");
            let Some(draft) = case
                .drafts
                .iter_mut()
                .find(|draft| draft.step == one.target_step)
            else {
                return self.note_here(failed("đặt vào một bước không có request"));
            };
            if !transfer::into_body(&mut draft.doc.body.text, &one.target_path, &variable) {
                let place = &one.target_path;
                return self.note_here(failed(&format!(
                    "không tìm được chỗ \"{place}\" trong body của {}: viết {{{{{variable}}}}} vào đó",
                    draft.step
                )));
            }
            variable
        } else if let Some(owner) = owner(&one.target_step) {
            self.names.of(&owner, &one.target_type)
        } else {
            // Property của một bước REST chính là tham số cùng tên của request đó.
            let variable =
                clean(&format!("{}_{}", one.target_step, one.target_type)).replace(' ', "_");
            let draft = case
                .drafts
                .iter_mut()
                .find(|draft| draft.step == one.target_step);
            let field = draft.and_then(|draft| {
                let doc = &mut draft.doc;
                let all = doc
                    .params
                    .iter_mut()
                    .chain(&mut doc.path_params)
                    .chain(&mut doc.headers);
                all.into_iter().find(|field| field.name == one.target_type)
            });
            let Some(field) = field else {
                return self.note_here(failed("đặt vào chỗ app chưa đặt được"));
            };
            field.value = Some(format!("{{{{{variable}}}}}"));
            field.enabled = true;
            variable
        };
        // Giá trị app tự sinh được đặt ngay trước request kế tiếp, nên chỉ đọc được từ đó trở đi.
        let result = clean(&format!("{}_{}", one.source_step, one.source_type));
        if scope.generated.contains(&result)
            && let Some(draft) = case.drafts.get_mut(position)
        {
            let value = format!("pm.variables.get({})", serde_json::Value::String(result));
            return draft.before.set(&target, &value);
        }
        // Script gắn vào request mà giá trị lấy ra từ đó, hoặc vào request đứng ngay trước transfer.
        let is_response = ["response", "responseasxml"]
            .iter()
            .any(|kind| one.source_type.eq_ignore_ascii_case(kind));
        let (at, value) = if is_response {
            let Some(at) = case
                .drafts
                .iter()
                .position(|draft| draft.step == one.source_step)
            else {
                return self.note_here(failed("lấy từ response của một bước không có request"));
            };
            match transfer::from_response(&mut case.drafts[at].after, &one.source_path) {
                Some(value) => (at, value),
                None => {
                    return self.note_here(failed(&format!(
                        "dùng đường dẫn \"{}\" chưa chuyển được",
                        one.source_path
                    )));
                }
            }
        } else {
            // Cột của data source có sẵn dưới tên của nó khi chạy với file dữ liệu.
            let source = if scope.sources.contains(&one.source_step) {
                clean(&one.source_type)
            } else if scope.computing.contains(&one.source_step) {
                // Cùng tên với `${bước#tên}`, nên điền một lần là đủ cho cả hai.
                let variable = clean(&format!("{}_{}", one.source_step, one.source_type));
                if !scope.generated.contains(&variable) {
                    self.note_here(failed(&format!(
                        "lấy kết quả của bước \"{}\" mà app chưa tính được: điền biến {{{{{variable}}}}}",
                        one.source_step
                    )));
                    self.expanded.unfilled.insert(variable.clone());
                }
                variable
            } else if let Some(from) = owner(&one.source_step) {
                self.names.of(&from, &one.source_type)
            } else {
                return self.note_here(failed("lấy từ chỗ app chưa lấy được"));
            };
            let value = format!("pm.variables.get({})", serde_json::Value::String(source));
            (position.saturating_sub(1), value)
        };
        match case.drafts.get_mut(at) {
            // Chưa có request nào đứng trước thì gán ngay trước request đầu tiên.
            Some(draft) if position == 0 => draft.before.set(&target, &value),
            Some(draft) => draft.after.set(&target, &value),
            None => self.note_here(failed("không có request nào để gắn vào")),
        }
    }
}
