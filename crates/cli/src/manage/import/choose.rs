//! Đọc theo định dạng và lựa chọn người dùng ghi, rồi chọn nhập những gì.

use std::{collections::HashSet, sync::Arc};

use anyhow::Result;
use s1post_exchange::{Format, OptionKind, OptionSpec};
use s1post_shared::import::{
    formats,
    plan::{Plan, Row},
    same_collection, same_environment,
    writer::{DotenvChoice, EnvValue, FileChoice, Take, TakeGlobals},
};
use s1post_store::Workspace;
use serde_json::{Map, Value};

use crate::{fail::Fail, manage::find};

/// Tên collection chứa request lẻ, giống app.
pub const GROUP: &str = "Đã nhập";

/// Đọc lại những file cần theo `--format` và `--option`.
pub fn read_as(mut plan: Plan, format: Option<&str>, options: &[String]) -> Result<Plan> {
    if format.is_none() && options.is_empty() {
        return Ok(plan);
    }
    let format = format.map(known).transpose()?;
    let mut used = vec![false; options.len()];
    let ids: Vec<String> = plan.rows.iter().map(|row| row.id.clone()).collect();
    for id in ids {
        let Some(row) = plan.rows.iter().find(|row| row.id == id) else {
            continue;
        };
        let Some(one) = format.or(row.format) else {
            continue;
        };
        let chosen = chosen(one.options(), options, &mut used)?;
        if format.is_none() && chosen.is_empty() {
            continue;
        }
        // Nguồn không đọc được thì không có gì để đọc lại, lỗi của nó đã nằm trong dòng.
        if let Ok(row) = plan.reread_as(&id, one, chosen) {
            plan = plan.with_row(row)?;
        }
    }
    if let Some(at) = used.iter().position(|used| !used) {
        return Err(Fail::usage(format!(
            "không định dạng nào ở đây có lựa chọn \"{}\"",
            options[at]
        ))
        .into());
    }
    Ok(plan)
}

fn known(id: &str) -> Result<&'static dyn Format> {
    formats().find(|format| format.id() == id).ok_or_else(|| {
        let mut ids: Vec<_> = formats().map(Format::id).collect();
        ids.sort_unstable();
        Fail::usage(format!(
            "không có định dạng \"{id}\". Các định dạng: {}",
            ids.join(", ")
        ))
        .into()
    })
}

/// Các lựa chọn mà một định dạng nhận, theo `specs` của nó. `used` đánh dấu những cái đã có nơi nhận.
pub fn chosen(
    specs: &[OptionSpec],
    options: &[String],
    used: &mut [bool],
) -> Result<Map<String, Value>> {
    let mut chosen = Map::new();
    for (at, typed) in options.iter().enumerate() {
        let (name, value) = typed
            .split_once('=')
            .ok_or_else(|| Fail::usage(format!("--option cần dạng TÊN=GIÁ TRỊ: \"{typed}\"")))?;
        let Some(spec) = specs.iter().find(|spec| spec.id == name) else {
            continue;
        };
        let read = match spec.kind {
            OptionKind::Toggle { .. } => value.parse::<bool>().ok().map(Value::from),
            OptionKind::Number { max, .. } => value
                .parse::<u32>()
                .ok()
                .filter(|number| *number <= max)
                .map(Value::from),
            OptionKind::Choice { values, .. } => values.contains(&value).then(|| value.into()),
            OptionKind::Text { .. } => Some(value.into()),
        };
        let wants = || match spec.kind {
            OptionKind::Toggle { .. } => "true hoặc false".to_owned(),
            OptionKind::Number { max, .. } => format!("số từ 0 tới {max}"),
            OptionKind::Choice { values, .. } => values.join(", "),
            OptionKind::Text { .. } => "chữ".to_owned(),
        };
        let value = read.ok_or_else(|| Fail::usage(format!("--option {name} nhận {}", wants())))?;
        chosen.insert(name.to_owned(), value);
        used[at] = true;
    }
    Ok(chosen)
}

/// `--replace` thay cả collection cùng tên, vì nhiều định dạng không có ID để nhận ra bản cũ. Cây nhập
/// vào nhận ID của bản nó sẽ thay. `name` là tên đã gõ ở `--name`.
pub fn aim_at_same_name(plan: &mut Plan, files: &Workspace, name: Option<&str>) -> Result<()> {
    let mut aimed = HashSet::new();
    for row in &mut plan.rows {
        let Some(Ok(bundle)) = Arc::get_mut(row).map(|row| &mut row.outcome) else {
            continue;
        };
        for tree in &mut bundle.collections {
            if same_collection(tree, files).is_some() {
                continue;
            }
            let wanted = find::normal(name.unwrap_or(tree.doc.name()));
            let known = files.collections().iter();
            let same: Vec<_> = known
                .filter(|id| {
                    let entry = files.get(id);
                    entry.is_ok_and(|entry| find::normal(entry.doc.name()) == wanted)
                })
                .collect();
            match same[..] {
                [] => {}
                // Nguồn có hai collection cùng tên thì cái sau vẫn là collection mới.
                [id] => {
                    if aimed.insert(id.clone()) {
                        tree.id.clone_from(id);
                    }
                }
                _ => {
                    return Err(Fail::refused(format!(
                        "workspace có {} collection tên \"{wanted}\" nên không biết thay cái nào",
                        same.len()
                    ))
                    .into());
                }
            }
        }
    }
    Ok(())
}

/// Nhập hết những gì đọc được, giống lựa chọn đặt sẵn của app.
pub fn all(plan: &Plan, files: &Workspace, place: Option<&str>, replace: bool) -> Vec<FileChoice> {
    let names = plan.environment_names();
    let one = |row: &Arc<Row>| {
        let bundle = row.outcome.as_ref().ok()?;
        if row.covered_by.is_some() {
            return None;
        }
        let take = |clash: bool| match replace && clash {
            true => Take::Replace,
            false => Take::Add,
        };
        let mut choice = FileChoice {
            file: row.id.clone(),
            collections: bundle
                .collections
                .iter()
                .map(|tree| take(same_collection(tree, files).is_some()))
                .collect(),
            environments: bundle
                .environments
                .iter()
                .zip(&names[&*row.id])
                .map(|(doc, name)| take(same_environment(doc, name, files).is_some()))
                .collect(),
            requests: !bundle.requests.is_empty() || !bundle.others.is_empty(),
            globals: match (bundle.globals.is_empty(), replace) {
                (true, _) => TakeGlobals::Skip,
                (false, true) => TakeGlobals::Overwrite,
                (false, false) => TakeGlobals::Missing,
            },
            place: place.map(str::to_owned),
            group: Some(GROUP.to_owned()),
            dotenv: None,
        };
        // File .env thì giá trị ở lại trên máy, environment chỉ ghi tên biến.
        if row.is_dotenv()
            && let Some(doc) = bundle.environments.first()
        {
            choice.environments.clear();
            choice.dotenv = Some(DotenvChoice {
                name: doc.name.clone(),
                into: same_environment(doc, &doc.name, files),
                variables: doc
                    .variables
                    .iter()
                    .map(|one| EnvValue {
                        name: one.name.clone(),
                        value: one
                            .value
                            .as_ref()
                            .map(s1post_core::value_to_text)
                            .unwrap_or_default(),
                        secret: one.secret,
                    })
                    .collect(),
                watch: false,
            });
        }
        Some(choice)
    };
    plan.rows.iter().filter_map(one).collect()
}
