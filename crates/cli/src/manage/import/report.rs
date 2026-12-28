//! In những gì sẽ nhập, hoặc vừa nhập.

use anyhow::Result;
use s1post_shared::{
    export::{PlainPart, PlainSecret},
    import::{
        plan::{Plan, Row},
        same_collection, same_environment,
        writer::ImportDone,
    },
};
use s1post_store::Tree;
use serde_json::{Value, json};

use crate::{
    args::ImportArgs,
    manage::{export, find, lint, out::Out, space::Space},
};

/// Tên nguồn đứng trước một câu, trống khi là chữ dán vào.
pub fn prefix(name: &str) -> String {
    match name {
        "" => String::new(),
        name => format!("{name}: "),
    }
}

fn errors(plan: &Plan) -> Vec<Value> {
    let error = |row: &std::sync::Arc<Row>| {
        let error = row.outcome.as_ref().err()?;
        Some(json!({
            "file": row.name,
            "message": error.message,
            "line": error.at.map(|at| at.0),
            "column": error.at.map(|at| at.1),
        }))
    };
    plan.rows.iter().filter_map(error).collect()
}

/// Số request trong một cây.
fn requests(tree: &Tree) -> usize {
    let own = usize::from(tree.doc.kind().is_item());
    own + tree.children.iter().map(requests).sum::<usize>()
}

pub fn preview(args: &ImportArgs, space: &Space, plan: &Plan, out: &Out) -> Result<u8> {
    let files = &space.files;
    let names = plan.environment_names();
    let mut shown = vec![];
    let mut lines = vec![];
    let mut noted = 0;
    for row in &plan.rows {
        let Ok(bundle) = &row.outcome else { continue };
        let format = row.format.map(|format| format.id());
        let title = row.format.map_or("", |format| format.name());
        let at = match row.name.as_str() {
            "" => "(chữ dán vào)",
            name => name,
        };
        lines.push(format!("{at}  [{title}]"));
        if let Some(holder) = &row.covered_by {
            lines.push(format!(
                "  bỏ qua: collection {holder} đã giữ mọi biến của file này"
            ));
        }
        let mut collections = vec![];
        for tree in &bundle.collections {
            let clash = same_collection(tree, files).map(|id| find::address(files, &id));
            let clash_text = clash.as_ref().map_or("", |_| " (đã có bản trùng)");
            let count = requests(tree);
            let name = tree.doc.name();
            lines.push(format!("  collection {name}: {count} request{clash_text}"));
            collections.push(json!({"name": name, "requests": count, "clash": clash}));
        }
        let mut environments = vec![];
        for (doc, name) in bundle.environments.iter().zip(&names[&*row.id]) {
            let clash = same_environment(doc, name, files).map(|id| find::address(files, &id));
            let clash_text = clash.as_ref().map_or("", |_| " (đã có bản trùng)");
            let count = doc.variables.len();
            let secrets = doc.variables.iter().filter(|one| one.secret).count();
            lines.push(format!("  environment {name}: {count} biến{clash_text}"));
            environments.push(json!({
                "name": name,
                "variables": count,
                "secrets": secrets,
                "clash": clash,
            }));
        }
        let lone = bundle.requests.len() + bundle.others.len();
        if lone > 0 {
            lines.push(format!("  {lone} request lẻ"));
        }
        if !bundle.globals.is_empty() {
            lines.push(format!("  {} biến toàn cục", bundle.globals.len()));
        }
        if !bundle.header_presets.is_empty() {
            lines.push(format!("  {} mẫu header", bundle.header_presets.len()));
        }
        for note in &bundle.notes {
            lines.push(format!("  ghi chú {}{}", prefix(&note.place), note.text));
        }
        noted += bundle.notes.len() + bundle.unlisted;
        let notes: Vec<_> = bundle
            .notes
            .iter()
            .map(|note| json!({"place": note.place, "text": note.text}))
            .collect();
        shown.push(json!({
            "file": row.name,
            "format": format,
            "formatName": title,
            "coveredBy": row.covered_by,
            "collections": collections,
            "environments": environments,
            "requests": lone,
            "globals": bundle.globals.len(),
            "headerPresets": bundle.header_presets.len(),
            "notes": notes,
            "unlisted": bundle.unlisted,
        }));
    }
    let errors = errors(plan);
    trouble(&errors, &plan.ignored, &mut lines);
    lines.push("Chưa ghi gì. Bỏ --dry-run để nhập".to_owned());
    let json = json!({
        "dryRun": true,
        "files": shown,
        "errors": errors,
        "ignored": plan.ignored,
    });
    out.emit(&json, || lines.join("\n"))?;
    let clean = noted == 0 && plan.ignored.is_empty();
    Ok(exit_code(&errors, args.strict && !clean))
}

fn trouble(errors: &[Value], ignored: &[String], lines: &mut Vec<String>) {
    if !errors.is_empty() {
        lines.push("Không đọc được:".to_owned());
        for error in errors {
            let file = prefix(error["file"].as_str().unwrap_or_default());
            let line = error["line"]
                .as_u64()
                .map(|line| format!("dòng {line}: "))
                .unwrap_or_default();
            let message = error["message"].as_str().unwrap_or_default();
            lines.push(format!("  {file}{line}{message}"));
        }
    }
    if !ignored.is_empty() {
        lines.push(format!("Bỏ qua vì không nhận ra: {}", ignored.join(", ")));
    }
}

/// Mẫu header không phải phần tử của cây nên được xét riêng.
fn plain_presets(space: &Space) -> Result<Vec<PlainSecret>> {
    let judge = space.judge()?;
    let presets = &space.files.manifest().header_presets;
    let found = presets.iter().flat_map(|preset| {
        let spots = judge.in_headers(&preset.headers).into_iter();
        spots.map(|spot| PlainSecret {
            item: String::new(),
            name: format!("mẫu header {}", preset.name),
            pointer: String::new(),
            part: PlainPart::Header,
            field: spot.field,
            from: Some(spot.from),
        })
    });
    Ok(found.collect())
}

pub fn done(
    args: &ImportArgs,
    space: &Space,
    plan: &Plan,
    done: &ImportDone,
    skipped: &[(String, String)],
    out: &Out,
) -> Result<u8> {
    let files = &space.files;
    let name = &files.manifest().name;
    let mut lines = vec![format!("Đã nhập vào \"{name}\":")];
    let mut imported = vec![];
    for item in &done.items {
        let Ok(entry) = files.get(&item.id) else {
            continue;
        };
        let title = entry.kind.title();
        lines.push(format!("  {title} {}", find::address(files, &entry.id)));
        imported.push(find::view(files, entry));
    }
    if done.globals > 0 {
        lines.push(format!("  {} biến toàn cục", done.globals));
    }
    if done.header_presets > 0 {
        lines.push(format!("  {} mẫu header", done.header_presets));
    }
    if !done.notes.is_empty() {
        lines.push("Ghi chú:".to_owned());
        for note in &done.notes {
            let file = prefix(&note.file);
            lines.push(format!("  {file}{}{}", prefix(&note.place), note.text));
        }
    }
    if done.unlisted > 0 {
        lines.push(format!("  và {} ghi chú nữa", done.unlisted));
    }
    let errors = errors(plan);
    trouble(&errors, &plan.ignored, &mut lines);
    if !skipped.is_empty() {
        lines.push("Chưa cất giá trị của biến bí mật:".to_owned());
        for (at, name) in skipped {
            lines.push(format!("  {name} ({at})"));
        }
        lines.push("Khi chạy, đưa giá trị vào bằng --env-var TÊN=\"$BIẾN\"".to_owned());
    }
    let ids: Vec<String> = done.items.iter().map(|item| item.id.clone()).collect();
    let mut plain = export::written_in(space, &ids)?;
    if done.header_presets > 0 {
        plain.extend(plain_presets(space)?);
    }
    if !plain.is_empty() {
        out.note(
            "Mật khẩu hoặc token viết thẳng đang nằm trong file của workspace, hãy đổi thành biến bí mật trước khi commit:",
        );
        for secret in &plain {
            out.note(&format!("  {}", export::spot(secret)));
        }
    }
    let scripts = lint::broken_scripts(files, &ids)?;
    if !scripts.is_empty() {
        out.note("Script cần sửa trước khi chạy:");
        for one in &scripts {
            let text = |key: &str| one[key].as_str().unwrap_or_default().to_owned();
            out.note(&format!(
                "  {}:{}: {}",
                text("file"),
                one["line"],
                text("message")
            ));
        }
    }
    let notes: Vec<_> = done
        .notes
        .iter()
        .map(|note| {
            json!({"file": note.file, "place": note.place, "text": note.text, "item": note.item})
        })
        .collect();
    let secrets: Vec<_> = skipped
        .iter()
        .map(|(at, name)| json!({"scope": at, "name": name}))
        .collect();
    let json = json!({
        "imported": imported,
        "globals": done.globals,
        "headerPresets": done.header_presets,
        "notes": notes,
        "unlisted": done.unlisted,
        "errors": errors,
        "ignored": plan.ignored,
        "secretsSkipped": secrets,
        "scriptProblems": scripts,
        "plainSecrets": plain
            .iter()
            .map(|one| json!({"name": one.name, "pointer": one.pointer}))
            .collect::<Vec<_>>(),
    });
    out.emit(&json, || lines.join("\n"))?;
    let clean = done.notes.is_empty()
        && done.unlisted == 0
        && plan.ignored.is_empty()
        && skipped.is_empty()
        && plain.is_empty()
        && scripts.is_empty();
    Ok(exit_code(&errors, args.strict && !clean))
}

/// One unreadable source fails the command even though the others went in: CI must not think it all did.
fn exit_code(errors: &[Value], strict_failed: bool) -> u8 {
    u8::from(!errors.is_empty() || strict_failed)
}
